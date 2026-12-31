// B-101c6 : l'adaptateur natif de `@naflow/bridge` (../../bridge.ts) a les types du pont du
// site (packages/naflow-bridge) : le code qui l'importe se vérifie pareil des deux côtés.
import * as natif from "../../bridge";
import type * as site from "../../../naflow-bridge/index";

export const compatible: {
  isNaflow: typeof site.isNaflow;
  ready: typeof site.ready;
  call: typeof site.call;
  device: typeof site.device;
  application: typeof site.application;
  haptics: typeof site.haptics;
  keepAwake: typeof site.keepAwake;
  clipboard: typeof site.clipboard;
  linking: typeof site.linking;
  permissions: typeof site.permissions;
} = natif;

export function erreur(e: natif.NaflowError): site.NaflowError {
  return e;
}
