import { cookies } from "next/headers";

// Lit un cookie de session : rendue à chaque requête, donc connectée.
export default async function Compte() {
  const session = (await cookies()).get("session");
  return (
    <main>
      <h1>Mon compte</h1>
      <p>{session ? "Connecté." : "Pas connecté."}</p>
    </main>
  );
}
