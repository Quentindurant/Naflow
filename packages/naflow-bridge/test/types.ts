// Vérifié par `tsc --noEmit` (CI) : les types publiés acceptent l'usage normal et refusent
// les erreurs courantes.
import { device, haptics, isNaflow, linking, permissions, ready, type NaflowError } from "@naflow/bridge";

async function usage(): Promise<void> {
  if (isNaflow() && (await ready())) {
    const d = await device.info();
    const plateforme: "android" | "ios" | "linux" | "macos" | "windows" | "other" | "web" = d.platform;
    void plateforme;
  }
  await haptics.impact("light");
  await linking.openURL("https://exemple.fr");
  try {
    await haptics.notification("success");
  } catch (e) {
    const code: NaflowError["code"] = (e as NaflowError).code;
    void code;
  }
  const etat: "undetermined" | "granted" | "denied" | "deniedForever" = await permissions.request("camera");
  void etat;
  // @ts-expect-error : permission inconnue
  await permissions.request("fusée");
  // @ts-expect-error : style inconnu
  await haptics.impact("fort");
  // @ts-expect-error : un lien est un texte
  await linking.openURL(42);
}
void usage;
