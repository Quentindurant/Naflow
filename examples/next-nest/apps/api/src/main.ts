import { creerApp } from "./app";

async function demarrer(): Promise<void> {
  const app = await creerApp();
  const port = Number(process.env.PORT ?? 4000);
  await app.listen(port);
  console.log(`API prête sur http://localhost:${port}/produits`);
}

void demarrer();
