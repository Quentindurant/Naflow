"use client";
import { useState } from "react";

export default function Compteur() {
  const [n, setN] = useState(0);
  const [nom] = useState<string>("Léa");
  const [ouvert, setOuvert] = useState(false);
  const remettre = () => setN(0);
  return (
    <main className="page">
      <h1>Bonjour {nom}</h1>
      <p>Compteur : {n}</p>
      <button disabled={n >= 3} onClick={() => setN((v) => v + 1)}>+1</button>
      <button onClick={() => setN(n - 1)}>-1</button>
      <button onClick={remettre}>Remettre à zéro</button>
      <button onClick={() => setOuvert(!ouvert)}>Détails</button>
      {ouvert && <p>{n > 2 ? "Beaucoup" : "Peu"}</p>}
    </main>
  );
}
