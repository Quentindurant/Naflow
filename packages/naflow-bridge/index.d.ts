/** Erreur d'un appel au téléphone. */
export interface NaflowError extends Error {
  code: "origin" | "too_large" | "invalid" | "unknown_method" | "not_allowed" | "not_declared" | "failed";
}

/** `true` dans une app Naflow (même avant que le pont soit branché). */
export function isNaflow(): boolean;

/** `true` quand le pont est branché (dans l'app) ; `false` tout de suite dans un navigateur. */
export function ready(): Promise<boolean>;

/** Appel brut d'une méthode du pont ; `fallback` est utilisé hors de l'app. */
export function call<T = unknown>(method: string, params?: unknown, fallback?: () => T | Promise<T>): Promise<T>;

export interface DeviceInfo {
  /** `android`, `ios`… dans l'app ; `web` dans un navigateur. */
  platform: "android" | "ios" | "linux" | "macos" | "windows" | "other" | "web";
  osVersion: string | null;
  androidApiLevel: number | null;
  manufacturer: string | null;
  model: string | null;
  arch: string | null;
  /** `null` quand le système ne le dit pas. */
  isEmulator: boolean | null;
  displayName: string;
}

export interface AppInfo {
  id: string | null;
  name: string | null;
  version: string | null;
  build: string | null;
  commit: string | null;
  buildDate: string | null;
}

export declare const device: {
  info(): Promise<DeviceInfo>;
};

export declare const application: {
  info(): Promise<AppInfo>;
};

export declare const haptics: {
  impact(style?: "light" | "medium" | "heavy"): Promise<void>;
  notification(kind?: "success" | "warning" | "error"): Promise<void>;
  selection(): Promise<void>;
};

export declare const keepAwake: {
  activate(): Promise<void>;
  deactivate(): Promise<void>;
};

export declare const clipboard: {
  setString(text: string): Promise<void>;
};

export declare const linking: {
  openURL(url: string): Promise<void>;
  getInitialURL(): Promise<string | null>;
};

/** Une permission, comme dans `naflow-modules`. */
export type PermissionName =
  | "camera"
  | "microphone"
  | "location"
  | "locationBackground"
  | "notifications"
  | "contacts"
  | "calendar"
  | "mediaLibrary";

/** Où en est une permission : `deniedForever` ne se change que dans les réglages. */
export type PermissionStatus = "undetermined" | "granted" | "denied" | "deniedForever";

export declare const permissions: {
  /** État, sans rien demander (`[web] pont` doit contenir `permissions.status`). */
  status(permission: PermissionName): Promise<PermissionStatus>;
  /** Affiche la demande du système si besoin et attend la réponse (`permissions.request`). */
  request(permission: PermissionName): Promise<PermissionStatus>;
};
