import { Button, Card, For, Row, Show, Text, TextInput, signal } from "@naflow/ui";

export default function Taches() {
  const saisie = signal("");
  const taches = signal<string[]>([]);
  const ajouter = () => {
    const titre = saisie.peek().trim();
    if (titre === "") return;
    taches.update((t) => [...t, titre]);
    saisie.set("");
  };
  return (
    <Card padding={16} gap={12}>
      <Text size={20} semibold>
        Tâches
      </Text>
      <Row gap={8}>
        <TextInput value={saisie} placeholder="Nouvelle tâche" label="nouvelle-tache" grow={1} onSubmit={ajouter} />
        <Button onClick={ajouter}>Ajouter</Button>
      </Row>
      <Show when={() => taches.get().length === 0} fallback={<Text color="#605E5A">{() => `${taches.get().length} à faire`}</Text>}>
        <Text color="#605E5A">Rien à faire 🎉</Text>
      </Show>
      <For each={() => taches.get()}>{(titre, i) => <Text>{`${i + 1}. ${titre}`}</Text>}</For>
    </Card>
  );
}
