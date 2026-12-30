import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  CalDavApiError,
  caldavKeys,
  createCalDavProfileTicket,
  fetchCalDavAccount,
  issueCalDavAppPassword,
  revokeCalDavAppPassword,
  type CalDavAppPassword,
  type IssuedCalDavAppPassword,
} from "@/lib/caldav-api";
import { cn } from "@/lib/utils";
import {
  CalendarSync,
  Copy,
  Download,
  Loader2,
  Smartphone,
  Trash2,
} from "lucide-react";

const DAVX5_PLAY_STORE_URL =
  "https://play.google.com/store/apps/details?id=at.bitfire.davdroid";
const DAVX5_F_DROID_URL = "https://f-droid.org/packages/at.bitfire.davdroid/";

type SetupTab = "apple" | "android" | "other";

const SETUP_TABS: { id: SetupTab; label: string }[] = [
  { id: "apple", label: "iPhone/Mac" },
  { id: "android", label: "Android" },
  { id: "other", label: "Andere" },
];

function formatDateTime(iso: string | null): string {
  if (!iso) return "nie";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleString("de-LU", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : "Aktion fehlgeschlagen.";
}

function CopyField({
  id,
  label,
  value,
  copied,
  onCopy,
}: {
  id: string;
  label: string;
  value: string;
  copied: boolean;
  onCopy: () => void;
}) {
  return (
    <div className="space-y-2">
      <Label htmlFor={id}>{label}</Label>
      <div className="flex gap-2">
        <Input
          id={id}
          readOnly
          value={value}
          className="font-mono text-xs"
          onFocus={(e) => e.target.select()}
        />
        <Button
          type="button"
          variant="secondary"
          size="icon"
          onClick={onCopy}
          aria-label={`${label} kopieren`}
        >
          <Copy className="h-4 w-4" />
        </Button>
      </div>
      {copied && (
        <p className="text-xs text-success-foreground">{label} kopiert.</p>
      )}
    </div>
  );
}

export function UserCalDavPage() {
  const queryClient = useQueryClient();
  const [tab, setTab] = useState<SetupTab>("apple");
  const [deviceName, setDeviceName] = useState("");
  // The plaintext exists only here, right after issuing — the server keeps a hash.
  const [issued, setIssued] = useState<IssuedCalDavAppPassword | null>(null);
  const [copiedField, setCopiedField] = useState<string | null>(null);
  const [profileRequested, setProfileRequested] = useState(false);
  const [revokeTarget, setRevokeTarget] = useState<CalDavAppPassword | null>(
    null,
  );

  const {
    data: account,
    isLoading,
    error: accountError,
  } = useQuery({
    queryKey: caldavKeys.account(),
    queryFn: fetchCalDavAccount,
    staleTime: 30_000,
    retry: (count, error) =>
      !(error instanceof CalDavApiError && [403, 503].includes(error.status)) &&
      count < 2,
  });

  const issueMutation = useMutation({
    mutationFn: issueCalDavAppPassword,
    onSuccess: (result) => {
      setIssued(result);
      setCopiedField(null);
      setDeviceName("");
      queryClient.invalidateQueries({ queryKey: caldavKeys.account() });
    },
  });

  const profileMutation = useMutation({
    mutationFn: createCalDavProfileTicket,
    onSuccess: (ticket) => {
      setProfileRequested(true);
      setDeviceName("");
      // Safari hands the .mobileconfig to Settings; the device list refreshes on the next visit.
      window.location.href = ticket.url;
      queryClient.invalidateQueries({ queryKey: caldavKeys.account() });
    },
  });

  const revokeMutation = useMutation({
    mutationFn: revokeCalDavAppPassword,
    onSuccess: (_, id) => {
      setRevokeTarget(null);
      if (issued?.id === id) setIssued(null);
      queryClient.invalidateQueries({ queryKey: caldavKeys.account() });
    },
  });

  const copy = async (field: string, value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedField(field);
    } catch {
      setCopiedField(null);
    }
  };

  const trimmedName = deviceName.trim();
  const busy = issueMutation.isPending || profileMutation.isPending;

  if (isLoading) {
    return (
      <Card>
        <CardContent className="flex items-center justify-center py-16">
          <Loader2
            className="h-6 w-6 animate-spin text-muted-foreground"
            aria-label="Laden"
          />
        </CardContent>
      </Card>
    );
  }

  if (accountError || !account) {
    const unavailable =
      accountError instanceof CalDavApiError && accountError.status === 503;
    return (
      <section>
        <h2 className="mb-4 text-lg font-semibold tracking-tight">
          Kalender-Apps
        </h2>
        <Card className="border-border/70 shadow-sm">
          <CardContent className="py-8 text-sm text-muted-foreground">
            {unavailable
              ? "Kalender-Apps sind auf diesem Server derzeit nicht verfügbar."
              : errorMessage(accountError)}
          </CardContent>
        </Card>
      </section>
    );
  }

  const credentials = issued ? (
    <div className="space-y-4">
      <Alert variant="success" className="text-sm">
        Das Passwort für „{issued.name}“ wird nur jetzt angezeigt. Trage es
        direkt in der Kalender-App ein — danach kann es nicht erneut abgerufen
        werden.
      </Alert>
      <CopyField
        id="caldav-server"
        label="Server-URL"
        value={issued.serverUrl}
        copied={copiedField === "server"}
        onCopy={() => copy("server", issued.serverUrl)}
      />
      <CopyField
        id="caldav-username"
        label="Benutzername"
        value={issued.username}
        copied={copiedField === "username"}
        onCopy={() => copy("username", issued.username)}
      />
      <CopyField
        id="caldav-password"
        label="Passwort"
        value={issued.password}
        copied={copiedField === "password"}
        onCopy={() => copy("password", issued.password)}
      />
      <Button
        type="button"
        variant="outline"
        size="sm"
        onClick={() => setIssued(null)}
      >
        Fertig
      </Button>
    </div>
  ) : null;

  const nameField = (
    <div className="space-y-2">
      <Label htmlFor="caldav-device-name">Gerätename</Label>
      <Input
        id="caldav-device-name"
        value={deviceName}
        maxLength={100}
        placeholder={
          tab === "android"
            ? "z. B. Pixel"
            : tab === "apple"
              ? "z. B. iPhone"
              : "z. B. Thunderbird"
        }
        onChange={(e) => setDeviceName(e.target.value)}
      />
    </div>
  );

  const issueButton = (
    <Button
      type="button"
      disabled={!trimmedName || busy}
      onClick={() => issueMutation.mutate({ name: trimmedName })}
    >
      {issueMutation.isPending ? (
        <>
          <Loader2 className="mr-2 h-4 w-4 animate-spin" />
          Erzeuge…
        </>
      ) : (
        "Passwort erzeugen"
      )}
    </Button>
  );

  return (
    <div className="space-y-8">
      <section>
        <h2 className="mb-4 text-lg font-semibold tracking-tight">
          Kalender-Apps
        </h2>
        <Card className="border-border/70 shadow-sm">
          <CardHeader className="pb-4">
            <div className="flex items-center gap-2">
              <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                <CalendarSync className="h-4 w-4" />
              </div>
              <CardTitle className="text-base">Verbundene Geräte</CardTitle>
            </div>
          </CardHeader>
          <CardContent className="space-y-4 text-sm text-muted-foreground">
            <p>
              Die internen Oscar-Kalender, auf die du Zugriff hast, erscheinen
              in der Kalender-App deines Telefons oder Computers. Wo du in Oscar
              schreiben darfst, kannst du auch dort Termine anlegen und
              bearbeiten. Jedes Gerät bekommt ein eigenes Passwort.
            </p>
            {account.appPasswords.length === 0 ? (
              <p className="text-foreground">Noch kein Gerät verbunden.</p>
            ) : (
              <ul className="divide-y divide-border/70 rounded-xl border border-border/70">
                {account.appPasswords.map((device) => (
                  <li
                    key={device.id}
                    className="flex items-center gap-3 px-4 py-3"
                  >
                    <Smartphone className="h-4 w-4 shrink-0" />
                    <div className="min-w-0 flex-1">
                      <p className="truncate font-medium text-foreground">
                        {device.name}
                      </p>
                      <p className="text-xs">
                        <span className="font-mono">{device.prefix}…</span> ·
                        erstellt {formatDateTime(device.createdAt)} · zuletzt
                        benutzt {formatDateTime(device.lastUsedAt)}
                      </p>
                    </div>
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon"
                      className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                      aria-label={`${device.name} entfernen`}
                      onClick={() => setRevokeTarget(device)}
                    >
                      <Trash2 className="h-4 w-4" />
                    </Button>
                  </li>
                ))}
              </ul>
            )}
          </CardContent>
        </Card>
      </section>

      <section>
        <Card className="border-border/70 shadow-sm">
          <CardHeader className="pb-4">
            <CardTitle className="text-base">Gerät hinzufügen</CardTitle>
          </CardHeader>
          <CardContent className="space-y-5 text-sm text-muted-foreground">
            <div
              role="tablist"
              aria-label="Gerätetyp"
              className="inline-flex rounded-xl border border-border/70 p-1"
            >
              {SETUP_TABS.map((t) => (
                <button
                  key={t.id}
                  type="button"
                  role="tab"
                  aria-selected={tab === t.id}
                  className={cn(
                    "rounded-lg px-3 py-1.5 text-sm font-medium transition-colors",
                    tab === t.id
                      ? "bg-primary text-primary-foreground shadow-sm"
                      : "text-muted-foreground hover:bg-accent/70 hover:text-foreground",
                  )}
                  onClick={() => {
                    setTab(t.id);
                    setIssued(null);
                    setProfileRequested(false);
                  }}
                >
                  {t.label}
                </button>
              ))}
            </div>

            {tab === "apple" && (
              <div role="tabpanel" className="space-y-4">
                <p>
                  Öffne diese Seite in Safari auf dem iPhone, iPad oder Mac und
                  lade das Konfigurationsprofil. Es enthält ein neues Passwort
                  für dieses Gerät. iOS zeigt das Profil als „nicht überprüft“
                  an — das ist erwartet.
                </p>
                {nameField}
                <Button
                  type="button"
                  disabled={!trimmedName || busy}
                  onClick={() => profileMutation.mutate({ name: trimmedName })}
                >
                  {profileMutation.isPending ? (
                    <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                  ) : (
                    <Download className="mr-2 h-4 w-4" />
                  )}
                  Profil laden
                </Button>
                {profileRequested && (
                  <Alert variant="info" className="text-sm">
                    iPhone/iPad: Einstellungen → Profil geladen → Installieren.
                    Mac: Systemeinstellungen → Allgemein → Geräteverwaltung. Der
                    Link ist 10 Minuten gültig und funktioniert nur einmal.
                  </Alert>
                )}
              </div>
            )}

            {tab === "android" && (
              <div role="tabpanel" className="space-y-4">
                <ol className="list-decimal space-y-1 pl-5">
                  <li>
                    Installiere DAVx5 aus dem{" "}
                    <a
                      className="text-primary underline-offset-4 hover:underline"
                      href={DAVX5_PLAY_STORE_URL}
                      target="_blank"
                      rel="noopener noreferrer"
                    >
                      Play Store
                    </a>{" "}
                    oder von{" "}
                    <a
                      className="text-primary underline-offset-4 hover:underline"
                      href={DAVX5_F_DROID_URL}
                      target="_blank"
                      rel="noopener noreferrer"
                    >
                      F-Droid
                    </a>
                    .
                  </li>
                  <li>Erzeuge hier ein Passwort für das Gerät.</li>
                  <li>
                    In DAVx5: Konto hinzufügen → „Mit URL und Benutzername
                    anmelden“ und Server-URL, Benutzername und Passwort
                    eintragen.
                  </li>
                  <li>
                    Die Kalender auswählen, die synchronisiert werden sollen.
                  </li>
                </ol>
                {credentials ?? (
                  <>
                    {nameField}
                    {issueButton}
                  </>
                )}
              </div>
            )}

            {tab === "other" && (
              <div role="tabpanel" className="space-y-4">
                <p>
                  Für jede CalDAV-fähige App (z. B. Thunderbird). Server-URL:{" "}
                  <span className="font-mono">{account.serverUrl}</span>,
                  Benutzername:{" "}
                  <span className="font-mono">{account.username}</span>.
                </p>
                {credentials ?? (
                  <>
                    {nameField}
                    {issueButton}
                  </>
                )}
              </div>
            )}

            {(issueMutation.isError || profileMutation.isError) && (
              <Alert variant="destructive">
                {errorMessage(issueMutation.error ?? profileMutation.error)}
              </Alert>
            )}
          </CardContent>
        </Card>
      </section>

      <Dialog
        open={!!revokeTarget}
        onOpenChange={(open) => {
          if (!open) {
            setRevokeTarget(null);
            revokeMutation.reset();
          }
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Gerät entfernen?</DialogTitle>
            <DialogDescription>
              „{revokeTarget?.name}“ verliert sofort den Zugriff auf die
              Oscar-Kalender. Die Termine selbst bleiben erhalten.
            </DialogDescription>
          </DialogHeader>
          {revokeMutation.isError && (
            <Alert variant="destructive">
              {errorMessage(revokeMutation.error)}
            </Alert>
          )}
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => setRevokeTarget(null)}
            >
              Abbrechen
            </Button>
            <Button
              type="button"
              variant="destructive"
              disabled={revokeMutation.isPending}
              onClick={() =>
                revokeTarget && revokeMutation.mutate(revokeTarget.id)
              }
            >
              {revokeMutation.isPending && (
                <Loader2 className="mr-2 h-4 w-4 animate-spin" />
              )}
              Entfernen
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
