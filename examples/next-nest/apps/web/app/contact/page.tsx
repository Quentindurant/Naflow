import { envoyerMessage } from "./actions";

// La page est statique, mais son formulaire appelle une action serveur : sans serveur
// Next.js, l'envoi ne marche pas. Elle reste donc connectée.
export default function Contact() {
  return (
    <main>
      <h1>Contact</h1>
      <form action={envoyerMessage}>
        <textarea name="message" required />
        <button type="submit">Envoyer</button>
      </form>
    </main>
  );
}
