// @naflow/bridge : les fonctions du téléphone depuis un site web (RFC 0003, B-015).
//
// Dans une app Naflow (coque web), les appels passent par le pont window.naflow, vérifié en
// Rust (origine, taille, forme, liste blanche). Dans un navigateur, chaque fonction a un repli
// sans erreur (API web quand elle existe, sinon rien) : le même code marche partout.
// Aucun accès à `window` au chargement du module : utilisable dans un rendu serveur (Next.js).

/** Repère ajouté au user-agent par la coque web de Naflow. */
const USER_AGENT_MARK = " Naflow";

function browserWindow() {
  return typeof window === "undefined" ? undefined : window;
}

/** `true` dans une app Naflow (même avant que le pont soit branché). */
export function isNaflow() {
  const w = browserWindow();
  if (!w) return false;
  if (w.naflow) return true;
  const agent = w.navigator && w.navigator.userAgent;
  return typeof agent === "string" && agent.includes(USER_AGENT_MARK);
}

let readyPromise;

/**
 * Attend le pont : `true` quand il est branché (dans l'app), `false` tout de suite dans un
 * navigateur (et pendant un rendu serveur).
 */
export function ready() {
  if (!isNaflow()) return Promise.resolve(false);
  if (!readyPromise) {
    const w = browserWindow();
    readyPromise = new Promise((resolve) => {
      if (w.naflow) {
        w.naflow.ready.then(() => resolve(true));
        return;
      }
      w.addEventListener("naflowready", () => resolve(true), { once: true });
    });
  }
  return readyPromise;
}

/** Erreur d'un appel : `code` vaut `origin`, `too_large`, `invalid`, `unknown_method`, `not_allowed`, `not_declared` (permission absente de l'app) ou `failed`. */
function failure(code, message) {
  const error = new Error(message);
  error.code = code;
  return error;
}

/** Appel brut d'une méthode du pont ; `fallback` est utilisé hors de l'app. */
export async function call(method, params, fallback) {
  if (await ready()) return browserWindow().naflow.call(method, params);
  if (fallback) return fallback();
  throw failure("unknown_method", `« ${method} » n'existe que dans l'app`);
}

const VIBRATIONS = { light: 10, medium: 20, heavy: 40, success: [20, 60, 20], warning: [30, 80, 30], error: [40, 60, 40, 60, 40], selection: 5 };

function vibrate(pattern) {
  const nav = browserWindow() && browserWindow().navigator;
  if (nav && typeof nav.vibrate === "function") nav.vibrate(pattern);
}

/** Schémas qu'un lien peut ouvrir : les autres sont refusés, comme dans l'app. */
const SAFE_SCHEMES = ["http:", "https:", "mailto:", "tel:", "sms:", "geo:"];

/** Appareil : `platform` vaut `android`, `ios`… dans l'app, `web` dans un navigateur. */
export const device = {
  info: () =>
    call("device.info", null, () => ({
      platform: "web",
      osVersion: null,
      androidApiLevel: null,
      manufacturer: null,
      model: null,
      arch: null,
      isEmulator: false,
      displayName: "Navigateur",
    })),
};

/** L'app : identifiant, version, commit… (`null` partout dans un navigateur). */
export const application = {
  info: () =>
    call("application.info", null, () => ({ id: null, name: null, version: null, build: null, commit: null, buildDate: null })),
};

/** Retour haptique (dans un navigateur : `navigator.vibrate` s'il existe, sinon rien). */
export const haptics = {
  impact: (style = "medium") => call("haptics.impact", style, () => vibrate(VIBRATIONS[style] ?? VIBRATIONS.medium)),
  notification: (kind = "success") =>
    call("haptics.notification", kind, () => vibrate(VIBRATIONS[kind] ?? VIBRATIONS.success)),
  selection: () => call("haptics.selection", null, () => vibrate(VIBRATIONS.selection)),
};

let wakeLock = null;

/** Garder l'écran allumé (dans un navigateur : Screen Wake Lock API si elle existe). */
export const keepAwake = {
  activate: () =>
    call("keepAwake.activate", null, async () => {
      const nav = browserWindow() && browserWindow().navigator;
      if (wakeLock || !nav || !nav.wakeLock) return;
      try {
        wakeLock = await nav.wakeLock.request("screen");
      } catch {
        wakeLock = null;
      }
    }),
  deactivate: () =>
    call("keepAwake.deactivate", null, async () => {
      const lock = wakeLock;
      wakeLock = null;
      if (lock) await lock.release();
    }),
};

/** Presse-papiers : écriture seulement (la lecture n'est pas ouverte aux sites). */
export const clipboard = {
  setString: (text) =>
    call("clipboard.setString", String(text), async () => {
      const nav = browserWindow() && browserWindow().navigator;
      if (!nav || !nav.clipboard) throw failure("failed", "presse-papiers indisponible dans ce navigateur");
      await nav.clipboard.writeText(String(text));
    }),
};

/** Liens : ouvrir dans l'app du système, lien qui a lancé l'app. */
export const linking = {
  openURL: (url) =>
    call("linking.openURL", String(url), () => {
      let parsed;
      try {
        parsed = new URL(String(url));
      } catch {
        throw failure("failed", `lien illisible : ${url}`);
      }
      if (!SAFE_SCHEMES.includes(parsed.protocol)) throw failure("failed", `schéma refusé : ${parsed.protocol}`);
      browserWindow()?.open(parsed.href, "_blank", "noopener");
    }),
  getInitialURL: () => call("linking.getInitialURL", null, () => null),
};

/** Noms de l'API Permissions des navigateurs, quand ils diffèrent. */
const WEB_PERMISSIONS = { location: "geolocation", locationBackground: "geolocation" };
const WEB_STATES = { granted: "granted", denied: "denied", prompt: "undetermined" };

/** État lu par l'API Permissions du navigateur ; « undetermined » si elle ne le dit pas. */
async function webPermission(name) {
  const nav = browserWindow() && browserWindow().navigator;
  if (!nav || !nav.permissions || !nav.permissions.query) return "undetermined";
  try {
    const result = await nav.permissions.query({ name: WEB_PERMISSIONS[name] || String(name) });
    return WEB_STATES[result.state] || "undetermined";
  } catch {
    return "undetermined";
  }
}

/**
 * Permissions (caméra, position…). Dans l'app, `request` affiche la demande du système et
 * attend la réponse de l'utilisateur ; les deux méthodes doivent être ouvertes au site
 * (`[web] pont` dans naflow.toml). Dans un navigateur, l'état vient de l'API Permissions s'il
 * existe ; `request` ne fait que le lire (la demande vient de l'API web elle-même, par
 * exemple `getUserMedia`).
 */
export const permissions = {
  status: (name) => call("permissions.status", String(name), () => webPermission(name)),
  request: (name) => call("permissions.request", String(name), () => webPermission(name)),
};
