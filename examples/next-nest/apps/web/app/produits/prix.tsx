"use client";

import { useEffect, useState } from "react";
import { API_URL } from "@/lib/produits";

/** Prix lu dans l'API NestJS, après l'affichage de la page. */
export function Prix({ id }: { id: string }) {
  const [texte, setTexte] = useState("…");
  useEffect(() => {
    fetch(`${API_URL}/produits/${id}`)
      .then((r) => (r.ok ? r.json() : Promise.reject(new Error(String(r.status)))))
      .then((p: { prixCentimes: number }) => setTexte(`${(p.prixCentimes / 100).toFixed(2).replace(".", ",")} €`))
      .catch(() => setTexte("prix indisponible"));
  }, [id]);
  return <span>{texte}</span>;
}
