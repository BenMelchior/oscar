import { Link } from '@tanstack/react-router';
import { useInstance } from '@/lib/instance';

const SECTIONS: { title: string; body: string[] }[] = [
  {
    title: 'Verantwortlich',
    body: [
      'Verantwortlich für die Daten auf diesem Server ist die Organisation, die ihn betreibt. Kontaktdaten stehen im Impressum.',
    ],
  },
  {
    title: 'Welche Daten über Sie gespeichert werden',
    body: [
      'Name, E-Mail-Adresse, Matrikel, Gruppen- und Rollenzugehörigkeit, optionales Profilbild, Einstellungen sowie die Push-Kennung Ihrer Geräte. Die Anmeldung ist passwortlos; gespeichert werden nur Prüfsummen von Links, Codes und Sitzungen, nie die Klartexte.',
      'Dienstpläne, Anwesenheiten, Ihre Rückmeldungen zu Einsätzen und Praktikumsbewertungen, die Sie betreffen. Sicherheitsrelevante Aktionen werden in einem Protokoll festgehalten; IP-Adressen darin werden nach 90 Tagen entfernt, die Einträge nach einem Jahr gelöscht.',
    ],
  },
  {
    title: 'Einsatzdaten',
    body: [
      'Patientenangaben, Adresse, Koordinaten, Sachverhalt, Objekt und Transportziel eines Einsatzes werden drei Stunden nach der letzten Alarm-Mail gelöscht. Eine Folge-Mail befüllt den Einsatz erneut und startet die Frist neu. Für Auswertungen bleiben Einsatznummer, Zeitpunkt, Stichwort, Ortschaft, Gemeinde, alarmierte Fahrzeuge, Schichtzuordnung und die Rückmeldungen.',
      'Verarbeitete Alarm- und Dienstplan-Mails werden sofort gelöscht. Abgelehnte Mails bleiben drei Tage zur Fehlersuche erhalten.',
      'Die Einsatzadresse wird vom Server zur Anzeige auf einer Karte an den Dienst Nominatim der OpenStreetMap Foundation übermittelt. Kartenkacheln lädt der Server für Sie, die Kartenanbieter sehen Ihre IP-Adresse nicht.',
    ],
  },
  {
    title: 'Ihre Rechte',
    body: [
      'Unter Einstellungen → „Meine Daten“ laden Sie alles herunter, was über Sie gespeichert ist. Ihr Konto können Sie auf Anfrage beim Betreiber löschen lassen; Name, E-Mail, Gruppen, Geräte und Zugänge werden dann gelöscht. Dienstpläne, Anwesenheiten und Rückmeldungen bleiben ohne Bezug zu Ihrer Person für Auswertungen erhalten.',
      'Sie haben außerdem das Recht auf Auskunft, Berichtigung, Einschränkung und Widerspruch und können sich bei der Aufsichtsbehörde beschweren (in Luxemburg: CNPD).',
    ],
  },
];

export function PrivacyPage() {
  const { data: instance } = useInstance();
  return (
    <main className="mx-auto max-w-2xl px-4 py-10">
      <h1 className="text-2xl font-semibold">Datenschutz{instance ? ` – ${instance.name}` : ''}</h1>
      {SECTIONS.map((section) => (
        <section key={section.title} className="mt-6">
          <h2 className="text-lg font-medium">{section.title}</h2>
          {section.body.map((paragraph) => (
            <p key={paragraph} className="mt-2 text-sm text-muted-foreground">
              {paragraph}
            </p>
          ))}
        </section>
      ))}
      <p className="mt-8 text-sm">
        {instance?.imprintUrl && (
          <a href={instance.imprintUrl} className="underline" target="_blank" rel="noopener noreferrer">
            Impressum
          </a>
        )}{' '}
        <Link to="/" className="underline">
          Zurück
        </Link>
      </p>
    </main>
  );
}
