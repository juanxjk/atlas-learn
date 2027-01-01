// Runs before the page is drawn, so the chosen theme shows from the first frame.
// A file, not an inline script: the content security policy allows only the app's own files.
// An unknown value matches no style, which is the same as following the system.
try {
  var theme = localStorage.getItem("atlas-learn.theme");
  if (theme) document.documentElement.dataset.theme = theme;
} catch {
  // Without storage the system setting decides.
}
