// Route dynamique SANS generateStaticParams : les numéros de commande ne sont pas connus au
// build. Elle reste connectée (rendue par le serveur).
export default async function Commande({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return (
    <main>
      <h1>Commande n° {id}</h1>
      <p>Suivi de la préparation.</p>
    </main>
  );
}
