import { Col } from "@naflow/ui";
import Compteur from "../components/Compteur";
import Taches from "../components/Taches";

// L'écran d'accueil (« / »), comme app/page.tsx de Next.js.
export default function Accueil() {
  // Visible dans les journaux de l'appareil (adb logcat) : « [js] Accueil affiché ».
  console.log("Accueil affiché");
  return (
    <Col gap={24}>
      <Compteur />
      <Taches />
    </Col>
  );
}
