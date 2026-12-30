import { useEffect, useRef, useState } from "react";
import { Link } from "@tanstack/react-router";
import { useMutation } from "@tanstack/react-query";
import { AuthLayout } from "@/components/auth/AuthLayout";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { activityLabel, respondWithSurveyToken } from "@/lib/activities-api";
import { CheckCircle2, Loader2, XCircle } from "lucide-react";

function parseToken(): string {
  const fragment = new URLSearchParams(window.location.hash.replace(/^#/, ""));
  const params = new URLSearchParams(window.location.search);
  return (fragment.get("token") ?? params.get("token") ?? "").trim();
}

/**
 * One-click answer from the survey mail. No session: the token alone identifies the member.
 * The POST runs once on mount; the URL is scrubbed so the token does not linger in history.
 */
export function ActivityRespondPage() {
  const [token] = useState(parseToken);
  const fired = useRef(false);

  const mutation = useMutation({
    mutationFn: (value: string) => respondWithSurveyToken(value),
  });
  const { mutate } = mutation;

  useEffect(() => {
    if (window.location.search) {
      window.history.replaceState(null, "", window.location.pathname);
    }
  }, []);

  useEffect(() => {
    if (fired.current || !token) return;
    fired.current = true;
    mutate(token);
  }, [token, mutate]);

  const result = mutation.data;
  const failed = !token || mutation.isError;
  const errorMessage = !token
    ? "Dieser Link ist ungültig oder abgelaufen."
    : mutation.error instanceof Error
      ? mutation.error.message
      : "Die Antwort konnte nicht gespeichert werden.";

  return (
    <AuthLayout mobileSubtitle="Umfrage">
      <div className="mx-auto w-full max-w-[400px]">
        {result ? (
          <div className="space-y-6">
            <div className="flex flex-col items-center text-center">
              <CheckCircle2 className="h-12 w-12 text-success" aria-hidden />
              <h2 className="mt-4 text-2xl font-semibold tracking-tight text-foreground">
                {result.answer === "present"
                  ? "Du bist angemeldet"
                  : "Du bist abgemeldet"}
              </h2>
              <p className="mt-2 text-sm text-muted-foreground">
                {result.answer === "present" ? "Angemeldet" : "Abgemeldet"} für{" "}
                <span className="font-medium text-foreground">
                  {activityLabel(result)}
                </span>{" "}
                ({result.groupName}).
              </p>
              <p className="mt-2 text-xs text-muted-foreground">
                Du kannst deine Antwort über die Links in der E-Mail ändern,
                solange die Umfrage läuft.
              </p>
            </div>
            <Button className="w-full" asChild>
              <Link
                to="/activities/$activityId"
                params={{ activityId: result.activityId }}
              >
                In Oscar öffnen
              </Link>
            </Button>
          </div>
        ) : failed ? (
          <div className="space-y-6">
            <div className="flex flex-col items-center text-center">
              <XCircle className="h-12 w-12 text-destructive" aria-hidden />
              <h2 className="mt-4 text-2xl font-semibold tracking-tight text-foreground">
                Antwort nicht gespeichert
              </h2>
            </div>
            <Alert variant="destructive">{errorMessage}</Alert>
            <Button className="w-full" variant="outline" asChild>
              <Link to="/">In Oscar öffnen</Link>
            </Button>
          </div>
        ) : (
          <div className="flex flex-col items-center justify-center py-16">
            <Loader2 className="h-12 w-12 animate-spin text-primary" />
            <p className="mt-4 text-lg font-medium text-foreground">
              Antwort wird gespeichert...
            </p>
          </div>
        )}
      </div>
    </AuthLayout>
  );
}
