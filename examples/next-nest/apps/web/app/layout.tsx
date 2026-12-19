import type { Metadata } from "next";
import type { ReactNode } from "react";

export const metadata: Metadata = {
  title: "Boulangerie de la Gare",
  description: "Projet de référence Naflow : Next.js + NestJS",
  manifest: "/manifest.webmanifest",
};

export default function Racine({ children }: { children: ReactNode }) {
  return (
    <html lang="fr">
      <body style={{ fontFamily: "system-ui, sans-serif", margin: 0, padding: 16 }}>
        <nav style={{ display: "flex", gap: 12, marginBottom: 16 }}>
          <a href="/">Accueil</a>
          <a href="/produits">Produits</a>
          <a href="/compte">Compte</a>
          <a href="/contact">Contact</a>
        </nav>
        {children}
      </body>
    </html>
  );
}
