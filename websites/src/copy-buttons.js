// Copy buttons: the one of a command, and one for each block of commands in the text.
for (const pre of document.querySelectorAll('pre:has(> code.language-sh)')) {
  const box = document.createElement("div");
  box.className = "commands";
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = "Copy";
  button.setAttribute("aria-label", "Copy the commands");
  pre.replaceWith(box);
  box.append(pre, button);
}

document.addEventListener("click", async ({ target }) => {
  const button = target.closest(".pn-command button, .commands button");
  if (!button) return;
  try {
    await navigator.clipboard.writeText(button.parentElement.querySelector("code").textContent.trim());
    button.textContent = "Copied";
  } catch {
    button.textContent = "Not copied";
  }
  setTimeout(() => { button.textContent = "Copy"; }, 2000);
});
