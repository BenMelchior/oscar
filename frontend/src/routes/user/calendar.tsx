import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import {
  buildGoogleCalendarSubscribeUrl,
  buildShiftCalendarUrls,
  fetchCalendarFeedStatus,
  getPublicApiOrigin,
  issueCalendarFeedToken,
  revokeCalendarFeed,
} from '@/lib/calendar-feed';
import { fetchMe } from '@/lib/auth';
import { Calendar, Copy, Loader2 } from 'lucide-react';

export function UserCalendarPage() {
  const queryClient = useQueryClient();
  const { data: user, isLoading } = useQuery({ queryKey: ['me'], queryFn: fetchMe });
  const canRosterRead = user?.permissions?.includes('rosters:read') ?? false;
  const [calendarCopyHint, setCalendarCopyHint] = useState<string | null>(null);

  const { data: feedStatus, isLoading: calendarStatusLoading } = useQuery({
    queryKey: ['calendar-feed'],
    queryFn: fetchCalendarFeedStatus,
    enabled: !!user && canRosterRead,
  });

  const calendarConfigured = feedStatus?.configured ?? false;
  // The token plaintext exists only in this component's state, right after
  // issuing — the server stores a hash and cannot re-display it.
  const [issuedToken, setIssuedToken] = useState<string | null>(null);

  const calendarIssueMutation = useMutation({
    mutationFn: issueCalendarFeedToken,
    onSuccess: (token) => {
      setIssuedToken(token);
      setCalendarCopyHint(null);
      queryClient.invalidateQueries({ queryKey: ['calendar-feed'] });
    },
  });

  const calendarRevokeMutation = useMutation({
    mutationFn: revokeCalendarFeed,
    onSuccess: () => {
      setIssuedToken(null);
      setCalendarCopyHint(null);
      queryClient.invalidateQueries({ queryKey: ['calendar-feed'] });
    },
  });

  const apiOrigin = typeof window !== 'undefined' ? getPublicApiOrigin() : '';
  const calendarUrls =
    issuedToken && apiOrigin ? buildShiftCalendarUrls(apiOrigin, issuedToken) : null;

  const copyToClipboard = async (label: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCalendarCopyHint(label);
    } catch {
      setCalendarCopyHint(null);
    }
  };

  if (isLoading || !user) {
    return (
      <Card>
        <CardContent className="flex items-center justify-center py-16">
          <Loader2 className="h-6 w-6 animate-spin text-muted-foreground" aria-label="Laden" />
        </CardContent>
      </Card>
    );
  }

  if (!canRosterRead) {
    return (
      <Card className="border-border/70 shadow-sm">
        <CardContent className="py-8 text-sm text-muted-foreground">
          Du hast keine Berechtigung, Dienstpläne zu lesen. Die Kalender-Funktion steht dir daher
          nicht zur Verfügung.
        </CardContent>
      </Card>
    );
  }

  return (
    <div className="space-y-8">
      <section>
        <h2 className="mb-4 text-lg font-semibold tracking-tight">Kalender</h2>
        <Card className="border-border/70 shadow-sm">
          <CardHeader className="pb-4">
            <div className="flex items-center gap-2">
              <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                <Calendar className="h-4 w-4" />
              </div>
              <CardTitle className="text-base">Schichten abonnieren</CardTitle>
            </div>
          </CardHeader>
          <CardContent className="space-y-4 text-sm text-muted-foreground">
            <p>
              Abonniere deine Schichten in Apple Kalender, Google Kalender oder Outlook. Der Kalender
              wird vom Gerät regelmäßig aktualisiert.
            </p>
            <p className="rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-amber-950 dark:text-amber-100">
              Der Link ist geheim wie ein Passwort. Wer ihn hat, sieht deine Schichten. Bei Verlust:
              Link widerrufen oder neu erzeugen.
            </p>

            {calendarStatusLoading ? (
              <div className="flex justify-center py-6">
                <Loader2 className="h-6 w-6 animate-spin text-muted-foreground" aria-label="Laden" />
              </div>
            ) : (
              <>
                {!calendarConfigured && (
                  <Button
                    type="button"
                    disabled={calendarIssueMutation.isPending}
                    onClick={() => calendarIssueMutation.mutate()}
                  >
                    {calendarIssueMutation.isPending ? (
                      <>
                        <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                        Erzeuge…
                      </>
                    ) : (
                      'Link erzeugen'
                    )}
                  </Button>
                )}

                {calendarConfigured && !issuedToken && (
                  <div className="space-y-3">
                    <p className="text-foreground">
                      Dein Kalender-Link ist aktiv. Aus Sicherheitsgründen wird die Adresse{' '}
                      <strong>nur einmal beim Erzeugen angezeigt</strong> und nicht gespeichert.
                      Wenn du sie erneut brauchst, erzeuge einen neuen Link — der alte funktioniert
                      dann nicht mehr.
                    </p>
                    <div className="flex flex-wrap gap-2">
                      <Button
                        type="button"
                        variant="secondary"
                        disabled={calendarIssueMutation.isPending || calendarRevokeMutation.isPending}
                        onClick={() => calendarIssueMutation.mutate()}
                      >
                        {calendarIssueMutation.isPending ? (
                          <>
                            <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                            Erzeuge…
                          </>
                        ) : (
                          'Neuen Link erzeugen'
                        )}
                      </Button>
                      <Button
                        type="button"
                        variant="outline"
                        className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                        disabled={calendarRevokeMutation.isPending || calendarIssueMutation.isPending}
                        onClick={() => calendarRevokeMutation.mutate()}
                      >
                        {calendarRevokeMutation.isPending ? (
                          <>
                            <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                            Widerruf…
                          </>
                        ) : (
                          'Link widerrufen'
                        )}
                      </Button>
                    </div>
                  </div>
                )}

                {calendarUrls && (
                  <div className="space-y-4">
                    <p className="font-medium text-foreground">
                      Abo-Link (in der Kalender-App als Internetkalender / per URL eintragen):
                    </p>
                    <Alert variant="success" className="text-sm">
                      Diese Adresse wird nur jetzt angezeigt — kopiere sie direkt in deine
                      Kalender-App. Nach dem Verlassen der Seite kann sie nicht erneut abgerufen
                      werden.
                    </Alert>
                    <div className="space-y-2">
                      <Label htmlFor="calendar-feed-https">HTTPS-URL</Label>
                      <Input
                        id="calendar-feed-https"
                        readOnly
                        value={calendarUrls.httpsUrl}
                        className="font-mono text-xs"
                        onFocus={(e) => e.target.select()}
                      />
                    </div>
                    <div className="space-y-2">
                      <Label htmlFor="calendar-feed-webcal">Webcal-URL</Label>
                      <Input
                        id="calendar-feed-webcal"
                        readOnly
                        value={calendarUrls.webcalUrl}
                        className="font-mono text-xs"
                        onFocus={(e) => e.target.select()}
                      />
                    </div>
                    {import.meta.env.DEV && !import.meta.env.VITE_API_ORIGIN?.trim() && (
                      <Alert variant="destructive" className="text-sm">
                        Lokal: setze{' '}
                        <code className="rounded bg-muted px-1 py-0.5 text-xs">
                          VITE_API_ORIGIN=http://127.0.0.1:8080
                        </code>{' '}
                        in <code className="rounded bg-muted px-1 py-0.5 text-xs">frontend/.env</code>,
                        damit Telefon und Desktop die API erreichen (nicht den Vite-Proxy).
                      </Alert>
                    )}
                    <div className="flex flex-col gap-2 sm:flex-row sm:flex-wrap">
                      <Button
                        type="button"
                        size="sm"
                        className="w-full sm:w-auto"
                        onClick={() => {
                          window.location.href = calendarUrls.webcalUrl;
                        }}
                      >
                        In Apple Kalender abonnieren
                      </Button>
                      <Button
                        type="button"
                        size="sm"
                        variant="outline"
                        className="w-full sm:w-auto"
                        onClick={() => {
                          window.open(
                            buildGoogleCalendarSubscribeUrl(calendarUrls.httpsUrl),
                            '_blank',
                            'noopener,noreferrer'
                          );
                        }}
                      >
                        In Google Kalender abonnieren
                      </Button>
                    </div>
                    <div className="flex flex-col gap-2 sm:flex-row sm:flex-wrap">
                      <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        className="w-full sm:w-auto"
                        onClick={() => copyToClipboard('https', calendarUrls.httpsUrl)}
                      >
                        <Copy className="mr-2 h-4 w-4" />
                        HTTPS-URL kopieren
                      </Button>
                      <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        className="w-full sm:w-auto"
                        onClick={() => copyToClipboard('webcal', calendarUrls.webcalUrl)}
                      >
                        <Copy className="mr-2 h-4 w-4" />
                        Webcal-URL kopieren
                      </Button>
                    </div>
                    {calendarCopyHint && (
                      <Alert variant="success" className="text-sm">
                        {calendarCopyHint === 'webcal'
                          ? 'Webcal-URL in die Zwischenablage kopiert.'
                          : 'HTTPS-URL in die Zwischenablage kopiert.'}
                      </Alert>
                    )}
                    <div className="flex flex-wrap gap-2">
                      <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        disabled={calendarIssueMutation.isPending || calendarRevokeMutation.isPending}
                        onClick={() => calendarIssueMutation.mutate()}
                      >
                        {calendarIssueMutation.isPending ? (
                          <>
                            <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                            Erzeuge…
                          </>
                        ) : (
                          'Neuen Link erzeugen'
                        )}
                      </Button>
                      <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                        disabled={calendarRevokeMutation.isPending || calendarIssueMutation.isPending}
                        onClick={() => calendarRevokeMutation.mutate()}
                      >
                        {calendarRevokeMutation.isPending ? (
                          <>
                            <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                            Widerruf…
                          </>
                        ) : (
                          'Link widerrufen'
                        )}
                      </Button>
                    </div>
                  </div>
                )}

                {(calendarIssueMutation.isError || calendarRevokeMutation.isError) && (
                  <Alert variant="destructive">
                    {calendarIssueMutation.error instanceof Error
                      ? calendarIssueMutation.error.message
                      : calendarRevokeMutation.error instanceof Error
                        ? calendarRevokeMutation.error.message
                        : 'Aktion fehlgeschlagen.'}
                  </Alert>
                )}
              </>
            )}
          </CardContent>
        </Card>
      </section>
    </div>
  );
}
