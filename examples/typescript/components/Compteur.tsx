import { Button, Card, Row, Text, signal } from "@naflow/ui";

export default function Compteur() {
  const total = signal(0);
  return (
    <Card padding={16} gap={12}>
      <Text size={32} bold>
        {() => `Compteur : ${total.get()}`}
      </Text>
      <Row gap={12}>
        <Button onClick={() => total.update((n) => n + 1)}>+1</Button>
        <Button variant="tonal" onClick={() => total.set(0)}>
          Remettre à zéro
        </Button>
      </Row>
    </Card>
  );
}
