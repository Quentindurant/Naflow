"use server";

// Action serveur : s'exécute sur le serveur Next.js, jamais dans le navigateur.
export async function envoyerMessage(formulaire: FormData): Promise<void> {
  const message = String(formulaire.get("message") ?? "").slice(0, 2000);
  console.log(`message reçu (${message.length} caractères)`);
}
