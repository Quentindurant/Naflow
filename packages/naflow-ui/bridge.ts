// `@naflow/bridge` dans une app native Naflow (B-101c6) : la même API que dans le site, où
// tout est asynchrone, servie par @naflow/ui. `naflow` fait pointer `@naflow/bridge` ici
// (alias esbuild, `paths` du tsconfig) : le code du site qui l'importe se compile tel quel.
// Dans l'app, `isNaflow()` vaut `true` et les replis du navigateur ne servent jamais.
import * as ui from "./index";

/** Erreur d'un appel au téléphone (comme dans `@naflow/bridge`). */
export interface NaflowError extends Error {
  code: "origin" | "too_large" | "invalid" | "unknown_method" | "not_allowed" | "not_declared" | "failed";
}

export type DeviceInfo = ui.DeviceInfo;
export type AppInfo = ui.AppInfo;
export type PermissionName = ui.Permission;
export type PermissionStatus = ui.PermissionStatus;

function failure(message: string, code: NaflowError["code"]): NaflowError {
  const e = new Error(message) as NaflowError;
  e.code = code;
  return e;
}

/** Une promesse, comme dans le site, pour un appel synchrone ou non de @naflow/ui. */
function later<T>(f: () => T | Promise<T>): Promise<T> {
  try {
    return Promise.resolve(f()).catch((e: unknown) => {
      throw typeof e === "object" && e !== null && "code" in e ? e : failure(String((e as Error)?.message ?? e), "failed");
    });
  } catch (e) {
    return Promise.reject(failure(String((e as Error)?.message ?? e), "failed"));
  }
}

/** `true` : le code tourne dans l'app. */
export function isNaflow(): boolean {
  return true;
}

/** Le pont est toujours branché dans l'app. */
export function ready(): Promise<boolean> {
  return Promise.resolve(true);
}

export const device = {
  info: (): Promise<DeviceInfo> => later(() => ui.device.info()),
};

export const application = {
  info: (): Promise<AppInfo> => later(() => ui.application.info()),
};

export const haptics = {
  impact: (style: ui.ImpactStyle = "medium"): Promise<void> => later(() => ui.haptics.impact(style)),
  notification: (kind: ui.NotificationFeedback = "success"): Promise<void> =>
    later(() => ui.haptics.notification(kind)),
  selection: (): Promise<void> => later(() => ui.haptics.selection()),
};

export const keepAwake = {
  activate: (): Promise<void> => later(() => ui.keepAwake.activate()),
  deactivate: (): Promise<void> => later(() => ui.keepAwake.deactivate()),
};

export const clipboard = {
  setString: (text: string): Promise<void> => later(() => ui.clipboard.setString(String(text))),
};

export const linking = {
  openURL: (url: string): Promise<void> => later(() => ui.linking.openURL(String(url))),
  getInitialURL: (): Promise<string | null> => later(() => ui.linking.getInitialURL()),
};

export const permissions = {
  status: (permission: PermissionName): Promise<PermissionStatus> =>
    later(() => ui.permissions.status(permission)),
  request: (permission: PermissionName): Promise<PermissionStatus> =>
    later(() => ui.permissions.request(permission)),
};

/** Les méthodes de `call`, avec leur paramètre, comme dans le pont du site. */
const METHODS: Record<string, (params: unknown) => Promise<unknown>> = {
  "device.info": () => device.info(),
  "application.info": () => application.info(),
  "haptics.impact": (p) => haptics.impact((p ?? "medium") as ui.ImpactStyle),
  "haptics.notification": (p) => haptics.notification((p ?? "success") as ui.NotificationFeedback),
  "haptics.selection": () => haptics.selection(),
  "keepAwake.activate": () => keepAwake.activate(),
  "keepAwake.deactivate": () => keepAwake.deactivate(),
  "clipboard.setString": (p) => clipboard.setString(String(p)),
  "linking.openURL": (p) => linking.openURL(String(p)),
  "linking.getInitialURL": () => linking.getInitialURL(),
  "permissions.status": (p) => permissions.status(p as PermissionName),
  "permissions.request": (p) => permissions.request(p as PermissionName),
};

/** Appel brut d'une méthode du pont ; `fallback` (pour le navigateur) ne sert pas ici. */
export function call<T = unknown>(method: string, params?: unknown, fallback?: () => T | Promise<T>): Promise<T> {
  void fallback;
  const run = Object.prototype.hasOwnProperty.call(METHODS, method) ? METHODS[method] : undefined;
  if (!run) return Promise.reject(failure(`méthode inconnue : ${method}`, "unknown_method"));
  return run(params) as Promise<T>;
}
