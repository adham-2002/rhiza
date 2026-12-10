/**
 * The picture a fresh install paints behind the window. It ships with the app, so it is served
 * from the bundle itself: no IPC round trip, no file-system permission and no CSP exception.
 * Replace the file at apps/desktop/public/backgrounds/ribbon-default.jpg to change the default.
 */
export const DEFAULT_BACKGROUND_IMAGE = "/backgrounds/ribbon-default.jpg";
