<?php
// SPDX-License-Identifier: Apache-2.0
// The adapters of counter.py, loose.py and shapes.fsl for the PHPUnit suite.
// FSL_FIXTURE names the one makeAdapter() returns.
declare(strict_types=1);

if (getenv('FSL_FIXTURE') === 'loose') {
    echo "printed while the adapter is loaded\n";
}

function fixtureAdapter(): Adapter
{
    return match ($name = getenv('FSL_FIXTURE')) {
        'loose' => new Loose(),
        'shapes' => new Shapes(),
        default => new Counter($name),
    };
}

class RuntimeError extends Exception
{
}

final class Counter implements Adapter
{
    private int $count = 0;
    private string $mode = 'Open';

    public function __construct(private string $variant)
    {
    }

    public function reset(): void
    {
        $this->count = 0;
        $this->mode = 'Open';
    }

    public function step(string $action, array $params): ?array
    {
        $rejected = ['ok' => false, 'kind' => 'requires_failed'];
        switch ($action) {
            case 'add':
                $n = $params['n'];
                if ($this->mode !== 'Open' || $this->count + $n > 3) {
                    return $rejected;
                }
                if (!($this->variant === 'missing_update' && $n === 2)) {
                    $this->count += $n;
                }
                return null;
            case 'close':
                if ($this->mode !== 'Open' && $this->variant !== 'missing_guard') {
                    return $rejected;
                }
                $this->mode = 'Closed';
                return null;
            case 'reopen':
                if ($this->mode !== 'Closed') {
                    return ['ok' => false];
                }
                if ($this->variant === 'exception') {
                    throw new RuntimeError('reopen is not implemented');
                }
                $this->count = $this->variant === 'out_of_range' ? -1 : 0;
                $this->mode = 'Open';
                return null;
        }
        throw new InvalidArgumentException($action);
    }

    public function observe(): array
    {
        return ['count' => $this->count, 'mode' => $this->mode];
    }
}

enum Mode: string
{
    case Open = 'Open';
}

final class Loose implements Adapter
{
    private static int $created = 0;
    private static bool $failReset = false;
    private array $observation = [];

    public function __construct()
    {
        self::$created += 1;
    }

    public function reset(): void
    {
        if (self::$failReset) {
            self::$failReset = false;
            throw new RangeException('reset failed');
        }
        $this->observation = ['count' => 0, 'mode' => 'Open'];
    }

    public function step(string $action, array $params): ?array
    {
        echo "printed by step $action\n";
        switch ($action) {
            case 'returns_true':
                return ['ok' => true];
            case 'ok_with_kind':
                return ['ok' => true, 'kind' => 'requires_failed', 'note' => 'extra'];
            case 'no_ok':
                return ['kind' => 'requires_failed'];
            case 'ok_is_zero':
                return ['ok' => 0];
            case 'reject':
                return ['ok' => false, 'kind' => $params['kind']];
            case 'write_fd_1':
                file_put_contents('php://fd/1', "written to file descriptor 1\n");
                return null;
            case 'child_process':
                proc_close(proc_open(['echo', 'printed by a child process'], [1 => STDOUT], $pipes));
                return null;
            case 'warn':
                trigger_error('a warning', E_USER_WARNING);
                return null;
            case 'raise':
                throw new DomainException('B');
            case 'raise_error':
                return intdiv(1, 0);
            case 'fail_next_reset':
                self::$failReset = true;
                return null;
            case 'count_instances':
                $this->observation = ['count' => self::$created, 'mode' => 'Open'];
                return null;
            case 'echo':
                $this->observation = ['count' => $params['value'], 'mode' => 'Open'];
                return null;
            case 'observe':
                $this->observation = [
                    'missing' => ['count' => 0],
                    'extra' => ['count' => 0, 'mode' => 'Open', 'at' => 'noon'],
                    'fraction' => ['count' => 1.0, 'mode' => 'Open'],
                    'nan' => ['count' => NAN, 'mode' => 'Open'],
                    'object' => ['count' => [new ArrayObject([1])], 'mode' => 'Open'],
                    'enum' => ['count' => 0, 'mode' => Mode::Open],
                    'bytes' => ['count' => 0, 'mode' => "\xff"],
                ][$params['as']];
        }
        return null;
    }

    public function observe(): array
    {
        return $this->observation;
    }
}

final class Shapes implements Adapter
{
    private array $state = [];

    public function reset(): void
    {
        $this->state = [
            'big' => 4294967296, 'flag' => false, 'pair' => ['at' => 0, 'mode' => 'Low'],
            'last' => null, 'inner' => null, 'count' => [0 => 0, 1 => 0],
            'seen' => ['Low' => false, 'High' => false], 'keys' => [], 'order' => [], 'links' => [],
        ];
    }

    public function step(string $action, array $params): ?array
    {
        ['k' => $k, 'm' => $m, 'b' => $b] = $params;
        if (count($this->state['order']) >= 2) {
            return ['ok' => false, 'kind' => 'requires_failed'];
        }
        $this->state['big'] += 1;
        $this->state['flag'] = $b;
        $this->state['pair'] = ['at' => $k, 'mode' => $m];
        $this->state['inner'] = ['kind' => 'some', 'value' => $this->state['last']];
        $this->state['last'] = $k;
        $this->state['count'][$k] += 1;
        $this->state['seen'][$m] = true;
        $this->state['order'][] = $k;
        $keys = array_unique($this->state['order']);
        sort($keys);
        $this->state['keys'] = $keys;
        $this->state['links'] = array_map(fn (int $key): array => [$key, $key], $keys);
        return null;
    }

    public function observe(): array
    {
        return $this->state;
    }
}
