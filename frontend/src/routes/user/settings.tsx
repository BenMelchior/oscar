import { useEffect, useRef, useState } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import {
  deleteMyAccount,
  deleteMyAvatar,
  downloadMyData,
  fetchMe,
  fetchMyAvatarBlob,
  sendTestPushNotification,
  updateMyEmail,
  uploadMyAvatar,
} from '@/lib/auth';
import { validateAvatarFile } from '@/lib/avatar-upload';
import { MobileAppLink } from '@/components/MobileAppLink';
import { OwnAuditLogCard } from '@/components/OwnAuditLogCard';
import { cn } from '@/lib/utils';
import { useTheme } from '@/lib/theme';
import { Download, ImagePlus, Loader2, Mail, QrCode, Smartphone, Trash2, User } from 'lucide-react';

export function UserSettingsPage() {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const { theme, setTheme } = useTheme();
  const fileRef = useRef<HTMLInputElement>(null);
  const { data: user, isLoading } = useQuery({ queryKey: ['me'], queryFn: fetchMe });
  const [email, setEmail] = useState('');

  useEffect(() => {
    if (user?.email != null) setEmail(user.email);
    else setEmail('');
  }, [user?.email]);

  const exportMutation = useMutation({ mutationFn: downloadMyData });

  const emailMutation = useMutation({
    mutationFn: updateMyEmail,
    onSuccess: ({ sessionRevoked }) => {
      if (sessionRevoked) {
        queryClient.clear();
        navigate({ to: '/auth/login' });
        return;
      }
      queryClient.invalidateQueries({ queryKey: ['me'] });
    },
  });

  const avatarQuery = useQuery({
    queryKey: ['me', 'avatar'],
    queryFn: fetchMyAvatarBlob,
    enabled: !!user?.hasAvatar,
  });

  const [avatarObjectUrl, setAvatarObjectUrl] = useState<string | null>(null);
  const [avatarValidationError, setAvatarValidationError] = useState<string | null>(null);
  useEffect(() => {
    const blob = avatarQuery.data;
    if (!blob) {
      setAvatarObjectUrl(null);
      return;
    }
    const url = URL.createObjectURL(blob);
    setAvatarObjectUrl(url);
    return () => URL.revokeObjectURL(url);
  }, [avatarQuery.data]);

  const uploadMutation = useMutation({
    mutationFn: uploadMyAvatar,
    onSuccess: () => {
      setAvatarValidationError(null);
      queryClient.invalidateQueries({ queryKey: ['me'] });
      queryClient.invalidateQueries({ queryKey: ['me', 'avatar'] });
    },
  });

  const deleteMutation = useMutation({
    mutationFn: deleteMyAvatar,
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['me'] });
      queryClient.removeQueries({ queryKey: ['me', 'avatar'] });
      setAvatarObjectUrl(null);
    },
  });

  const [confirmDelete, setConfirmDelete] = useState(false);
  const deleteAccountMutation = useMutation({
    mutationFn: deleteMyAccount,
    onSuccess: () => {
      setConfirmDelete(false);
      // Nothing of the deleted member may stay in this browser's cache.
      queryClient.clear();
      navigate({ to: '/auth/login' });
    },
  });

  const testPushMutation = useMutation({
    mutationFn: sendTestPushNotification,
  });

  const trimmed = email.trim();
  const savedEmail = (user?.email ?? '').trim();
  const emailDirty = trimmed !== savedEmail;
  const emailLooksValid =
    trimmed.length > 0 && trimmed.includes('@') && /\.[^.\s@]+$/.test(trimmed.split('@')[1] ?? '');

  if (isLoading || !user) {
    return (
      <Card>
        <CardContent className="flex items-center justify-center py-16">
          <Loader2 className="h-6 w-6 animate-spin text-muted-foreground" aria-label="Laden" />
        </CardContent>
      </Card>
    );
  }

  return (
    <div className="space-y-8">
      <section>
        <h2 className="mb-4 text-lg font-semibold tracking-tight">Allgemein</h2>
        <Card className="border-border/70 shadow-sm">
          <CardHeader className="pb-4">
            <CardTitle className="text-base">Design</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="inline-flex rounded-lg border border-border p-1">
              <Button
                type="button"
                variant={theme === 'light' ? 'default' : 'ghost'}
                size="sm"
                onClick={() => setTheme('light')}
              >
                Hell
              </Button>
              <Button
                type="button"
                variant={theme === 'dark' ? 'default' : 'ghost'}
                size="sm"
                onClick={() => setTheme('dark')}
              >
                Dunkel
              </Button>
              <Button
                type="button"
                variant={theme === 'system' ? 'default' : 'ghost'}
                size="sm"
                onClick={() => setTheme('system')}
              >
                System
              </Button>
            </div>
          </CardContent>
        </Card>
      </section>
      <section>
        <h2 className="mb-4 text-lg font-semibold tracking-tight">Mobile App</h2>
        <div className="space-y-6">
        <Card className="border-border/70 shadow-sm">
          <CardHeader className="pb-4">
            <div className="flex items-center gap-2">
              <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                <QrCode className="h-4 w-4" />
              </div>
              <CardTitle className="text-base">App einrichten</CardTitle>
            </div>
          </CardHeader>
          <CardContent>
            <MobileAppLink />
          </CardContent>
        </Card>
        <Card className="border-border/70 shadow-sm">
          <CardHeader className="pb-4">
            <div className="flex items-center gap-2">
              <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                <Smartphone className="h-4 w-4" />
              </div>
              <CardTitle className="text-base">Push-Benachrichtigungen</CardTitle>
            </div>
          </CardHeader>
          <CardContent className="space-y-4">
            <p className="text-sm text-muted-foreground">
              Sende eine Testbenachrichtigung an alle mit diesem Konto registrierten Mobilgeräte.
              Melde dich zuerst in der Oscar Mobile App an und erlaube Benachrichtigungen.
            </p>
            <Button
              type="button"
              variant="secondary"
              disabled={testPushMutation.isPending}
              onClick={() => testPushMutation.mutate()}
            >
              {testPushMutation.isPending ? (
                <>
                  <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                  Senden…
                </>
              ) : (
                'Testbenachrichtigung senden'
              )}
            </Button>
            {testPushMutation.isError && (
              <Alert variant="destructive">
                {testPushMutation.error instanceof Error
                  ? testPushMutation.error.message
                  : 'Testbenachrichtigung konnte nicht gesendet werden.'}
              </Alert>
            )}
            {testPushMutation.isSuccess && (
              <Alert variant="success">
                Testbenachrichtigung an {testPushMutation.data.sentCount} von{' '}
                {testPushMutation.data.deviceCount} Gerät
                {testPushMutation.data.deviceCount === 1 ? '' : 'en'} gesendet.
              </Alert>
            )}
          </CardContent>
        </Card>
        </div>
      </section>
      <section>
        <h2 className="mb-4 text-lg font-semibold tracking-tight">Profil</h2>
        <div className="space-y-6">
          <Card className="border-border/70 shadow-sm">
            <CardHeader className="pb-4">
              <div className="flex items-center gap-2">
                <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                  <Mail className="h-4 w-4" />
                </div>
                <CardTitle className="text-base">E-Mail-Adresse</CardTitle>
              </div>
            </CardHeader>
            <CardContent className="space-y-4">
              <div className="flex flex-col gap-4 sm:flex-row sm:items-end">
                <div className="min-w-0 flex-1 space-y-2">
                  <Label htmlFor="user-settings-email">E-Mail</Label>
                  <Input
                    id="user-settings-email"
                    type="email"
                    autoComplete="email"
                    value={email}
                    onChange={(e) => setEmail(e.target.value)}
                    disabled={emailMutation.isPending}
                    className="max-w-md"
                  />
                </div>
                <Button
                  type="button"
                  className="w-full shrink-0 sm:w-auto"
                  disabled={!emailDirty || !emailLooksValid || emailMutation.isPending}
                  onClick={() => emailMutation.mutate(trimmed)}
                >
                  {emailMutation.isPending ? (
                    <>
                      <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                      Speichern…
                    </>
                  ) : (
                    'Speichern'
                  )}
                </Button>
              </div>
              {emailMutation.isError && (
                <Alert variant="destructive">
                  {emailMutation.error instanceof Error
                    ? emailMutation.error.message
                    : 'E-Mail konnte nicht gespeichert werden.'}
                </Alert>
              )}
              {emailMutation.isSuccess && (
                <Alert variant="success">
                  {emailMutation.data.message ?? 'Bestätigungslink gesendet.'}
                </Alert>
              )}
            </CardContent>
          </Card>

          <Card className="border-border/70 shadow-sm">
            <CardHeader className="pb-4">
              <div className="flex items-center gap-2">
                <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                  <ImagePlus className="h-4 w-4" />
                </div>
                <CardTitle className="text-base">Profilbild</CardTitle>
              </div>
            </CardHeader>
            <CardContent>
              <div
                className={cn(
                  'flex flex-col gap-6 rounded-xl border border-dashed border-border/80 bg-muted/20 p-5 sm:flex-row sm:items-center'
                )}
              >
                <div
                  className={cn(
                    'relative flex h-28 w-28 shrink-0 items-center justify-center overflow-hidden rounded-full border-2 border-border bg-background shadow-inner',
                    avatarObjectUrl && 'border-primary/25'
                  )}
                >
                  {avatarObjectUrl ? (
                    <img
                      src={avatarObjectUrl}
                      alt=""
                      className="h-full w-full object-cover"
                    />
                  ) : (
                    <User className="h-12 w-12 text-muted-foreground/60" />
                  )}
                </div>
                <div className="min-w-0 flex-1 space-y-3">
                  <div className="flex flex-wrap gap-2">
                    <input
                      ref={fileRef}
                      type="file"
                      accept="image/jpeg,image/png,image/webp,image/gif"
                      className="hidden"
                      onChange={async (e) => {
                        const f = e.target.files?.[0];
                        e.target.value = '';
                        if (!f) return;
                        const err = await validateAvatarFile(f);
                        if (err) {
                          setAvatarValidationError(err);
                          return;
                        }
                        setAvatarValidationError(null);
                        uploadMutation.mutate(f);
                      }}
                    />
                    <Button
                      type="button"
                      variant="secondary"
                      disabled={uploadMutation.isPending || deleteMutation.isPending}
                      onClick={() => fileRef.current?.click()}
                    >
                      {uploadMutation.isPending ? (
                        <>
                          <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                          Hochladen…
                        </>
                      ) : (
                        <>
                          <ImagePlus className="mr-2 h-4 w-4" />
                          Bild auswählen
                        </>
                      )}
                    </Button>
                    {user.hasAvatar && (
                      <Button
                        type="button"
                        variant="outline"
                        className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                        disabled={uploadMutation.isPending || deleteMutation.isPending}
                        onClick={() => deleteMutation.mutate()}
                      >
                        {deleteMutation.isPending ? (
                          <>
                            <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                            Entfernen…
                          </>
                        ) : (
                          <>
                            <Trash2 className="mr-2 h-4 w-4" />
                            Entfernen
                          </>
                        )}
                      </Button>
                    )}
                  </div>
                  {(avatarValidationError || uploadMutation.isError || deleteMutation.isError) && (
                    <Alert variant="destructive">
                      {avatarValidationError ??
                        (uploadMutation.error instanceof Error
                          ? uploadMutation.error.message
                          : deleteMutation.error instanceof Error
                            ? deleteMutation.error.message
                            : 'Aktion fehlgeschlagen.')}
                    </Alert>
                  )}
                </div>
              </div>
            </CardContent>
          </Card>

          <Card className="border-border/70 shadow-sm">
            <CardHeader className="pb-4">
              <div className="flex items-center gap-2">
                <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                  <Download className="h-4 w-4" />
                </div>
                <CardTitle className="text-base">Meine Daten</CardTitle>
              </div>
            </CardHeader>
            <CardContent className="space-y-4">
              <p className="text-sm text-muted-foreground">
                Alle über dich gespeicherten Daten als JSON-Datei: Profil, Gruppen, Dienste,
                Rückmeldungen, Anwesenheiten, Praktika mit Bewertungen, Geräte und Protokoll. Für
                die Löschung deiner Daten wende dich an die Verwaltung deiner Einheit.
              </p>
              <Button
                type="button"
                variant="outline"
                disabled={exportMutation.isPending}
                onClick={() => exportMutation.mutate()}
              >
                {exportMutation.isPending ? (
                  <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                ) : (
                  <Download className="mr-2 h-4 w-4" />
                )}
                Daten herunterladen
              </Button>
              {exportMutation.isError && (
                <Alert variant="destructive">
                  {exportMutation.error instanceof Error
                    ? exportMutation.error.message
                    : 'Datenexport fehlgeschlagen.'}
                </Alert>
              )}
            </CardContent>
          </Card>
          <OwnAuditLogCard />
        </div>
      </section>
      <section>
        <h2 className="mb-4 text-lg font-semibold tracking-tight">Konto löschen</h2>
        <Card className="border-destructive/30 shadow-sm">
          <CardContent className="space-y-4 pt-6">
            <p className="text-sm text-muted-foreground">
              Löscht dein Konto unwiderruflich: Name, E-Mail, Profilbild, Gruppenzuordnungen,
              Sitzungen und Geräte. Deine Rückmeldungen und Teilnahmen bleiben anonym erhalten,
              ebenso die Einsatzdaten der Feuerwehr.
            </p>
            <Button
              type="button"
              variant="outline"
              className="text-destructive hover:bg-destructive/10 hover:text-destructive"
              onClick={() => {
                deleteAccountMutation.reset();
                setConfirmDelete(true);
              }}
            >
              <Trash2 className="mr-2 h-4 w-4" />
              Konto löschen
            </Button>
          </CardContent>
        </Card>
      </section>
      <Dialog
        open={confirmDelete}
        onOpenChange={(open) => {
          if (!deleteAccountMutation.isPending) setConfirmDelete(open);
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Konto endgültig löschen?</DialogTitle>
            <DialogDescription>
              Dein Konto und deine persönlichen Daten auf diesem Server werden unwiderruflich
              gelöscht.
            </DialogDescription>
          </DialogHeader>
          {deleteAccountMutation.isError && (
            <Alert variant="destructive">
              {deleteAccountMutation.error instanceof Error
                ? deleteAccountMutation.error.message
                : 'Konto konnte nicht gelöscht werden.'}
            </Alert>
          )}
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              disabled={deleteAccountMutation.isPending}
              onClick={() => setConfirmDelete(false)}
            >
              Abbrechen
            </Button>
            <Button
              type="button"
              variant="destructive"
              disabled={deleteAccountMutation.isPending}
              onClick={() => deleteAccountMutation.mutate()}
            >
              {deleteAccountMutation.isPending ? (
                <>
                  <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                  Löschen…
                </>
              ) : (
                'Konto löschen'
              )}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
