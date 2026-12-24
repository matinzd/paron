// Copy buttons: for the command of the start page, and for each block of commands in the text.
const addButton = (box, label) => {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = "Copy";
  button.setAttribute("aria-label", label);
  box.append(button);
};

for (const box of document.querySelectorAll(".pn-command")) addButton(box, "Copy the command");
for (const pre of document.querySelectorAll("pre:has(> code.language-sh)")) {
  const box = document.createElement("div");
  box.className = "commands";
  pre.replaceWith(box);
  box.append(pre);
  addButton(box, "Copy the commands");
}

// Tells a screen reader the result, because the label of the button stays the same.
const status = document.createElement("div");
status.className = "status";
status.setAttribute("role", "status");
document.body.append(status);

let clearing;
document.addEventListener("click", async ({ target }) => {
  const button = target.closest(".pn-command button, .commands button");
  if (!button) return;
  let result = "Copied";
  try {
    await navigator.clipboard.writeText(button.parentElement.querySelector("code").textContent.trim());
  } catch {
    result = "Not copied";
  }
  button.textContent = status.textContent = result;
  setTimeout(() => { button.textContent = "Copy"; }, 2000);
  clearTimeout(clearing);
  clearing = setTimeout(() => { status.textContent = ""; }, 2000);
});
