"use client";

import { useState } from "react";
import { haptics, isNaflow } from "@naflow/bridge";

/**
 * Bouton « Ajouter » : dans l'app mobile (Naflow), le téléphone vibre ; dans un navigateur,
 * vibration si le navigateur sait le faire, sinon rien. Le même code partout (@naflow/bridge).
 */
export function Ajouter({ nom }: { nom: string }) {
  const [ajoute, setAjoute] = useState(false);
  return (
    <button
      type="button"
      onClick={async () => {
        setAjoute(true);
        await haptics.impact("light");
      }}
      title={isNaflow() ? "dans l'app" : "dans le navigateur"}
    >
      {ajoute ? `${nom} ajouté` : "Ajouter"}
    </button>
  );
}
