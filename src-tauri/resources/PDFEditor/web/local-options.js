document.addEventListener('webviewerloaded', () => {
  const options = window.PDFViewerApplicationOptions;
  options.set('disablePreferences', true);
  options.set('enableScripting', false);
  options.set('enablePermissions', true);
  options.set('enableGuessAltText', false);
  options.set('enableAltTextModelDownload', false);
  options.set('enableSignatureEditor', true);
});