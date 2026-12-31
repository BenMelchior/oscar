import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { useMutation } from "@tanstack/react-query";
import { login, setPendingVerifyEmail } from "@/lib/auth";
import { AuthLayout } from "@/components/auth/AuthLayout";
import { MobileAppLink } from "@/components/MobileAppLink";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useInstance, type DemoInfo } from "@/lib/instance";
import { ArrowRight, FlaskConical, Loader2, Mail, ShieldCheck, Smartphone } from "lucide-react";

export function LoginPage() {
  const navigate = useNavigate();
  const [email, setEmail] = useState("");

  const loginMutation = useMutation({
    mutationFn: () => login(email),
    onSuccess: () => {
      setPendingVerifyEmail(email);
      navigate({ to: "/auth/verify" });
    },
  });

  const { data: instance } = useInstance();
  const demo = instance?.demo;

  // The demo login needs no mail: `verify` checks the published code. `login` only records the
  // request; it may be throttled (every visitor shares the address), which is fine.
  const demoMutation = useMutation({
    mutationFn: async (info: DemoInfo) => {
      await login(info.loginEmail).catch(() => undefined);
      return info;
    },
    onSuccess: (info) => {
      setPendingVerifyEmail(info.loginEmail);
      navigate({ to: "/auth/verify" });
    },
  });

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    loginMutation.mutate();
  };

  return (
    <AuthLayout mobileSubtitle="Anmelden, um fortzufahren">
      <div className="mb-8">
        <h2 className="text-2xl font-bold tracking-tight text-foreground md:text-3xl">
          Willkommen zurück
        </h2>
        <p className="mt-2 text-muted-foreground">
          Gib deine E-Mail ein. Wir senden dir einen Magic Link und einen
          6-stelligen Code.
        </p>
      </div>

      <form onSubmit={handleSubmit} className="space-y-5">
        <div className="space-y-2">
          <Label htmlFor="email">E-Mail</Label>
          <div className="relative">
            <Mail className="pointer-events-none absolute left-3.5 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
            <Input
              id="email"
              type="email"
              placeholder="name@feuerwehr.example"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              required
              autoFocus
              autoComplete="email"
              inputMode="email"
              disabled={loginMutation.isPending}
              className="h-12 rounded-xl bg-card pl-11 text-base shadow-sm md:text-sm"
            />
          </div>
        </div>

        {loginMutation.isError && (
          <Alert variant="destructive">
            {loginMutation.error instanceof Error
              ? loginMutation.error.message
              : "Etwas ist schiefgelaufen"}
          </Alert>
        )}

        <Button
          type="submit"
          size="lg"
          className="h-12 w-full rounded-xl bg-brand-gradient text-base font-semibold shadow-lg shadow-brand-blue/25 transition-[box-shadow,filter] hover:brightness-110 hover:shadow-brand-blue/35 disabled:shadow-none"
          disabled={loginMutation.isPending || !email.includes("@")}
        >
          {loginMutation.isPending ? (
            <>
              <Loader2 className="h-4 w-4 animate-spin" />
              Wird gesendet…
            </>
          ) : (
            <>
              Mit E-Mail fortfahren
              <ArrowRight className="h-4 w-4" />
            </>
          )}
        </Button>
      </form>

      {demo && (
        <div className="mt-8 rounded-2xl border border-primary/30 bg-primary/5 p-5">
          <div className="flex items-center gap-2 font-semibold text-foreground">
            <FlaskConical className="h-4 w-4 text-primary" />
            Demo-Zugang
          </div>
          <dl className="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
            <dt className="text-muted-foreground">E-Mail</dt>
            <dd className="font-mono text-foreground">{demo.loginEmail}</dd>
            <dt className="text-muted-foreground">Code</dt>
            <dd className="font-mono tracking-widest text-foreground">{demo.loginCode}</dd>
          </dl>
          <p className="mt-3 text-xs text-muted-foreground">
            Alle Daten werden täglich um {demo.resetsAt} Uhr zurückgesetzt.
          </p>
          <Button
            type="button"
            variant="outline"
            className="mt-4 h-11 w-full rounded-xl"
            disabled={demoMutation.isPending}
            onClick={() => demoMutation.mutate(demo)}
          >
            {demoMutation.isPending ? (
              <Loader2 className="h-4 w-4 animate-spin" />
            ) : null}
            Als Demo-Admin anmelden
          </Button>
        </div>
      )}

      <details className="mt-8 rounded-2xl border border-border/70 p-4 text-sm">
        <summary className="flex cursor-pointer items-center gap-2 font-medium text-foreground">
          <Smartphone className="h-4 w-4 text-primary" />
          Mobile App einrichten
        </summary>
        <div className="mt-4">
          <MobileAppLink />
        </div>
      </details>

      <p className="mt-8 flex items-start justify-center gap-2 text-center text-xs text-muted-foreground">
        <ShieldCheck className="mt-0.5 h-3.5 w-3.5 shrink-0 text-primary" />
        <span>
          Passwortlose Anmeldung · Link und Code sind 15 Minuten gültig.
        </span>
      </p>
      {(instance?.privacyUrl || instance?.imprintUrl) && (
        <p className="mt-3 flex justify-center gap-4 text-center text-xs text-muted-foreground">
          {instance.privacyUrl && (
            <a href={instance.privacyUrl} target="_blank" rel="noopener noreferrer" className="underline">
              Datenschutz
            </a>
          )}
          {instance.imprintUrl && (
            <a href={instance.imprintUrl} target="_blank" rel="noopener noreferrer" className="underline">
              Impressum
            </a>
          )}
        </p>
      )}
    </AuthLayout>
  );
}
