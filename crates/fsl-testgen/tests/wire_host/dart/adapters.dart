// SPDX-License-Identifier: Apache-2.0
// The adapters of counter.py, loose.py and shapes.fsl for the package:test
// suite. FSL_FIXTURE names the one makeAdapter() returns.
import 'dart:ffi';
import 'dart:io';

import 'conformance_test.dart';

Adapter fixtureAdapter() {
  final name = Platform.environment['FSL_FIXTURE']!;
  return switch (name) {
    'loose' => Loose(),
    'shapes' => Shapes(),
    _ => Counter(name),
  };
}

class RuntimeError implements Exception {
  final String message;
  RuntimeError(this.message);
  @override
  String toString() => 'RuntimeError: $message';
}

class Counter implements Adapter {
  final String variant;
  int count = 0;
  String mode = 'Open';

  Counter(this.variant);

  @override
  void reset() {
    count = 0;
    mode = 'Open';
  }

  @override
  StepResult? step(String action, Map<String, dynamic> params) {
    switch (action) {
      case 'add':
        final n = params['n'] as int;
        if (mode != 'Open' || count + n > 3) return StepResult(false, 'requires_failed');
        if (!(variant == 'missing_update' && n == 2)) count += n;
      case 'close':
        if (mode != 'Open' && variant != 'missing_guard') return StepResult(false, 'requires_failed');
        mode = 'Closed';
      case 'reopen':
        if (mode != 'Closed') return StepResult(false);
        if (variant == 'exception') throw RuntimeError('reopen is not implemented');
        count = variant == 'out_of_range' ? -1 : 0;
        mode = 'Open';
      default:
        throw ArgumentError(action);
    }
    return null;
  }

  @override
  Map<String, dynamic> observe() => {'count': count, 'mode': mode};
}

class Encodable {
  Object toJson() => 0;
}

class Loose implements Adapter {
  static int created = 0;
  static bool failReset = false;
  static bool asyncReset = false;
  Map<String, dynamic> observation = {};

  Loose() {
    created += 1;
  }

  @override
  void reset() {
    if (failReset) {
      failReset = false;
      throw RangeError('reset failed');
    }
    observation = {'count': 0, 'mode': 'Open'};
    if (asyncReset) {
      asyncReset = false;
      return Future<void>.value() as dynamic;
    }
  }

  @override
  StepResult? step(String action, Map<String, dynamic> params) {
    print('printed by step $action');
    stdout.writeln('written to stdout by $action');
    switch (action) {
      case 'ok_with_kind':
        return StepResult(true, 'requires_failed');
      case 'reject':
        return StepResult(false, params['kind'] as String?);
      case 'write_fd_1':
        const text = 'written to file descriptor 1\n';
        final c = DynamicLibrary.process();
        final malloc = c.lookupFunction<Pointer<Uint8> Function(Size), Pointer<Uint8> Function(int)>('malloc');
        final write = c.lookupFunction<IntPtr Function(Int, Pointer<Uint8>, Size),
            int Function(int, Pointer<Uint8>, int)>('write');
        final memory = malloc(text.length)..asTypedList(text.length).setAll(0, text.codeUnits);
        write(1, memory, text.length);
      case 'child_process':
        // The only synchronous child inherits nothing, so this one is not waited for.
        Process.start('sh', ['-c', 'echo printed by a child process'], mode: ProcessStartMode.inheritStdio);
      case 'raise':
        throw StateError('B');
      case 'fail_next_reset':
        failReset = true;
      case 'async_next_reset':
        asyncReset = true;
      case 'count_instances':
        observation = {'count': created, 'mode': 'Open'};
      case 'echo':
        observation = {'count': params['value'], 'mode': 'Open'};
      case 'observe':
        observation = <String, Map<String, dynamic>>{
          'missing': {'count': 0},
          'extra': {'count': 0, 'mode': 'Open', 'at': 'noon'},
          'fraction': {'count': 1.0, 'mode': 'Open'},
          'nan': {'count': double.nan, 'mode': 'Open'},
          'set': {'count': [{1}], 'mode': 'Open'},
          'int_key': {'count': {0: 1}, 'mode': 'Open'},
          'object': {'count': Encodable(), 'mode': 'Open'},
        }[params['as']]!;
    }
    return null;
  }

  @override
  Map<String, dynamic> observe() => observation;
}

class Shapes implements Adapter {
  late Map<String, dynamic> state;
  final keys = <int>{};

  @override
  void reset() {
    keys.clear();
    state = {
      'big': 4294967296,
      'flag': false,
      'pair': {'at': 0, 'mode': 'Low'},
      'last': null,
      'inner': null,
      'count': {'0': 0, '1': 0},
      'seen': {'Low': false, 'High': false},
      'keys': <int>[],
      'order': <int>[],
      'links': <List<int>>[],
    };
  }

  @override
  StepResult? step(String action, Map<String, dynamic> params) {
    final k = params['k'] as int;
    final m = params['m'] as String;
    if ((state['order'] as List).length >= 2) return StepResult(false, 'requires_failed');
    keys.add(k);
    final sorted = keys.toList()..sort();
    state['big'] += 1;
    state['flag'] = params['b'] as bool;
    state['pair'] = {'at': k, 'mode': m};
    state['inner'] = {'kind': 'some', 'value': state['last']};
    state['last'] = k;
    state['count']['$k'] += 1;
    state['seen'][m] = true;
    state['keys'] = sorted;
    state['order'] = [...state['order'] as List, k];
    state['links'] = [for (final key in sorted) [key, key]];
    return null;
  }

  @override
  Map<String, dynamic> observe() => state;
}
