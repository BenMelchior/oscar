import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { useMutation } from "@tanstack/react-query";
import { confirmEmailChange } from "@/lib/auth";
import { AuthLayout } from "@/components/auth/AuthLayout";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";

/** The token travels in the URL fragment, so it never reaches a server or access log. */
function readFragmentToken(): string | undefined {
  return new URLSearchParams(window.location.hash.replace(/^#/, "")).get("token") ?? undefined;
}

export function ConfirmEmailPage() {
  const [token] = useState(readFragmentToken);

  useEffect(() => {
    if (window.location.hash) {
      window.history.replaceState(null, "", window.location.pathname);
    }
  }, []);

  const confirm = useMutation({ mutationFn: () => confirmEmailChange(token ?? "") });

  return (
    <AuthLayout mobileSubtitle="E-Mail-Adresse bestätigen">
      <div className="mx-auto flex max-w-sm flex-col gap-4 py-12">
        <h1 className="text-2xl font-semibold">E-Mail-Adresse bestätigen</h1>
        {!token && <Alert variant="destructive">Dieser Link ist unvollständig oder abgelaufen.</Alert>}
        {token && !confirm.isSuccess && (
          <>
            <p className="text-sm text-muted-foreground">
              Mit der Bestätigung wird diese Adresse zur Anmeldeadresse deines Kontos. Du musst dich
              danach auf allen Geräten neu anmelden.
            </p>
            {confirm.isError && (
              <Alert variant="destructive">
                {confirm.error instanceof Error ? confirm.error.message : "Bestätigung fehlgeschlagen"}
              </Alert>
            )}
            <Button onClick={() => confirm.mutate()} disabled={confirm.isPending}>
              Bestätigen
            </Button>
          </>
        )}
        {confirm.isSuccess && (
          <>
            <Alert>Die E-Mail-Adresse wurde geändert.</Alert>
            <Button asChild>
              <Link to="/auth/login">Zur Anmeldung</Link>
            </Button>
          </>
        )}
      </div>
    </AuthLayout>
  );
}
