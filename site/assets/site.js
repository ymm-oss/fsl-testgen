// SPDX-License-Identifier: Apache-2.0
const board = document.querySelector(".board");
for (const button of document.querySelectorAll("[data-mode]")) {
  button.addEventListener("click", () => {
    board.classList.toggle("fixed", button.dataset.mode === "drive");
    for (const option of board.querySelectorAll("[data-mode]")) {
      option.setAttribute("aria-pressed", String(option === button));
    }
    for (const view of board.querySelectorAll("[data-view]")) {
      view.hidden = view.dataset.view !== button.dataset.mode;
    }
  });
}
// The other language opens at the section being read.
const locale = document.querySelector(".locale");
function keepSection() {
  if (locale) locale.hash = document.getElementById(location.hash.slice(1)) ? location.hash : "";
}
window.addEventListener("hashchange", keepSection);
keepSection();
