import { Link, useNavigate } from "@tanstack/react-router";
import { useCallback, useEffect, useRef, useState } from "react";
import { useMutation } from "@tanstack/react-query";
import {
  verifyWithToken,
  verifyWithCode,
  markAuthenticated,
  getPendingVerifyEmail,
  clearPendingVerifyEmail,
  normalizeEmail,
} from "@/lib/auth";
import { AuthLayout } from "@/components/auth/AuthLayout";
import { OscarMark } from "@/components/brand/OscarLogo";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { ArrowLeft, Loader2, MailOpen } from "lucide-react";
import { cn } from "@/lib/utils";
import { useInstance } from "@/lib/instance";

function parseSearch(): { token?: string; email?: string } {
  // The link carries the token in the fragment, which browsers never send to a server. The
  // query form is still read so links from mails sent before this change keep working.
  const fragment = new URLSearchParams(window.location.hash.replace(/^#/, ""));
  const params = new URLSearchParams(window.location.search);
  return {
    token: fragment.get("token") ?? params.get("token") ?? undefined,
    email: fragment.get("email") ?? params.get("email") ?? undefined,
  };
}

const CODE_LENGTH = 6;

function CodeInput({
  value,
  onChange,
  disabled,
  error,
}: {
  value: string;
  onChange: (value: string) => void;
  disabled?: boolean;
  error?: boolean;
}) {
  const inputRefs = useRef<(HTMLInputElement | null)[]>([]);
  const digits = value
    .split("")
    .concat(Array(CODE_LENGTH - value.length).fill(""));
  const activeIndex = Math.min(value.length, CODE_LENGTH - 1);

  const setDigit = useCallback(
    (index: number, char: string) => {
      const next = value.split("");
      next[index] = char.replace(/\D/g, "");
      const joined = next.join("").slice(0, CODE_LENGTH);
      onChange(joined);
    },
    [value, onChange],
  );

  const handleKeyDown = (
    index: number,
    e: React.KeyboardEvent<HTMLInputElement>,
  ) => {
    if (e.key === "Backspace" && !digits[index] && index > 0) {
      onChange(value.slice(0, -1));
      inputRefs.current[index - 1]?.focus();
    }
  };

  const handleInput = (index: number, e: React.FormEvent<HTMLInputElement>) => {
    const val = (e.target as HTMLInputElement).value;
    if (val.length > 1) {
      // Paste: take first 6 digits
      const nums = val.replace(/\D/g, "").slice(0, CODE_LENGTH);
      onChange(nums);
      const nextFocus = Math.min(index + nums.length, CODE_LENGTH - 1);
      inputRefs.current[nextFocus]?.focus();
      return;
    }
    setDigit(index, val);
    if (val && index < CODE_LENGTH - 1) {
      inputRefs.current[index + 1]?.focus();
    }
  };

  return (
    <div className="flex justify-between gap-2 sm:justify-center sm:gap-3">
      {Array.from({ length: CODE_LENGTH }).map((_, i) => (
        <input
          key={i}
          ref={(el) => {
            inputRefs.current[i] = el;
          }}
          type="text"
          inputMode="numeric"
          autoComplete={i === 0 ? "one-time-code" : "off"}
          autoFocus={i === 0}
          maxLength={6}
          value={digits[i] ?? ""}
          onInput={(e) => handleInput(i, e)}
          onKeyDown={(e) => handleKeyDown(i, e)}
          disabled={disabled}
          className={cn(
            "h-14 w-12 rounded-xl border-2 bg-card text-center text-2xl font-semibold tabular-nums text-foreground shadow-sm transition-all focus-visible:outline-none focus-visible:ring-4 focus-visible:ring-primary/20 disabled:cursor-not-allowed disabled:opacity-50 sm:w-14",
            error
              ? "border-destructive"
              : i === activeIndex
                ? "border-primary"
                : "border-input",
            digits[i] && !error && "border-primary/60",
          )}
          aria-label={`Ziffer ${i + 1}`}
        />
      ))}
    </div>
  );
}

export function VerifyPage() {
  const navigate = useNavigate();
  // Capture token/email once, then scrub them from the address bar so the
  // magic-link secret doesn't linger in history, synced tabs, or screenshots (F2).
  const [{ token: urlToken, email: urlEmail }] = useState(parseSearch);
  const searchEmail = getPendingVerifyEmail() ?? urlEmail;
  const [code, setCode] = useState("");

  useEffect(() => {
    if (window.location.search || window.location.hash) {
      window.history.replaceState(null, "", window.location.pathname);
    }
  }, []);

  const onSuccess = () => {
    // Session tokens arrive as HttpOnly cookies; nothing to store client-side.
    clearPendingVerifyEmail();
    markAuthenticated();
    navigate({ to: "/" });
  };

  const tokenMutation = useMutation({
    mutationFn: () => verifyWithToken(urlToken!),
    onSuccess,
  });

  const codeMutation = useMutation({
    mutationFn: (value: string) => verifyWithCode(searchEmail ?? "", value),
    onSuccess,
  });

  useEffect(() => {
    if (urlToken && !tokenMutation.isPending && !tokenMutation.isSuccess) {
      tokenMutation.mutate();
    }
  }, [urlToken]);

  // Demo login: the code is published by the instance, so fill it in and submit once.
  const { data: instance } = useInstance();
  const demoCode =
    !urlToken &&
    instance?.demo &&
    searchEmail &&
    normalizeEmail(searchEmail) === normalizeEmail(instance.demo.loginEmail)
      ? instance.demo.loginCode
      : undefined;
  const demoSubmitted = useRef(false);
  const { mutate: submitCode } = codeMutation;
  useEffect(() => {
    if (!demoCode || demoSubmitted.current) return;
    demoSubmitted.current = true;
    submitCode(demoCode);
  }, [demoCode, submitCode]);

  const isPending = tokenMutation.isPending || codeMutation.isPending;
  const isError = tokenMutation.isError || codeMutation.isError;
  const error =
    (tokenMutation.error ?? codeMutation.error) instanceof Error
      ? (tokenMutation.error ?? codeMutation.error)!.message
      : "Verifizierung fehlgeschlagen";

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (urlToken) {
      tokenMutation.mutate();
    } else {
      codeMutation.mutate(code);
    }
  };

  // Submit as soon as the sixth digit lands; the button stays as a fallback.
  const handleCodeChange = (next: string) => {
    if (codeMutation.isError) codeMutation.reset();
    setCode(next);
    if (next.length === CODE_LENGTH && searchEmail && !codeMutation.isPending) {
      codeMutation.mutate(next);
    }
  };

  // Magic link verification in progress
  if (urlToken && tokenMutation.isPending) {
    return (
      <AuthLayout mobileSubtitle="Anmeldung wird verifiziert">
        <div className="flex flex-col items-center justify-center py-16 text-center">
          <span className="relative flex h-20 w-20 items-center justify-center rounded-[26%] bg-brand-gradient text-white shadow-lg shadow-brand-blue/30">
            <OscarMark className="h-14 w-14" />
            <span className="absolute -bottom-1.5 -right-1.5 flex h-7 w-7 items-center justify-center rounded-full border-2 border-background bg-card">
              <Loader2 className="h-4 w-4 animate-spin text-primary" />
            </span>
          </span>
          <p className="mt-6 text-lg font-semibold text-foreground">
            Magic Link wird geprüft…
          </p>
          <p className="mt-1 text-sm text-muted-foreground">
            Du wirst gleich angemeldet.
          </p>
        </div>
      </AuthLayout>
    );
  }

  // Code entry form
  return (
    <AuthLayout mobileSubtitle="Gib deinen Verifizierungscode ein">
      <div className="mb-8">
        <span className="mb-5 flex h-12 w-12 items-center justify-center rounded-2xl bg-accent text-accent-foreground">
          <MailOpen className="h-6 w-6" />
        </span>
        <h2 className="text-2xl font-bold tracking-tight text-foreground md:text-3xl">
          Prüfe deine E-Mails
        </h2>
        {searchEmail ? (
          <p className="mt-2 text-muted-foreground">
            Wir haben einen 6-stelligen Code gesendet an{" "}
            <span className="font-semibold text-foreground">{searchEmail}</span>
            . Du kannst auch den Link in der E-Mail öffnen.
          </p>
        ) : (
          <p className="mt-2 text-muted-foreground">
            Gib den 6-stelligen Code aus deiner E-Mail ein.{" "}
            <Link
              to="/auth/login"
              className="font-medium text-primary underline-offset-4 hover:underline"
            >
              Zurück zur Anmeldung
            </Link>
          </p>
        )}
      </div>

      <form onSubmit={handleSubmit} className="space-y-6">
        <div className="space-y-3">
          <p className="text-sm font-medium text-muted-foreground">
            Verifizierungscode
          </p>
          <CodeInput
            value={code || demoCode || ""}
            onChange={handleCodeChange}
            disabled={isPending}
            error={!!isError}
          />
        </div>

        {isError && <Alert variant="destructive">{error}</Alert>}

        <Button
          type="submit"
          size="lg"
          className="h-12 w-full rounded-xl bg-brand-gradient text-base font-semibold shadow-lg shadow-brand-blue/25 transition-[box-shadow,filter] hover:brightness-110 hover:shadow-brand-blue/35 disabled:shadow-none"
          disabled={isPending || !searchEmail || code.length !== CODE_LENGTH}
        >
          {isPending ? (
            <>
              <Loader2 className="h-4 w-4 animate-spin" />
              Wird verifiziert…
            </>
          ) : (
            "Anmelden"
          )}
        </Button>

        <Button
          asChild
          variant="ghost"
          className="w-full rounded-xl text-muted-foreground"
        >
          <Link to="/auth/login">
            <ArrowLeft className="h-4 w-4" />
            Andere E-Mail verwenden
          </Link>
        </Button>
      </form>

      <p className="mt-6 text-center text-xs text-muted-foreground">
        Der Code läuft nach 15 Minuten ab · Prüfe auch den Spam-Ordner.
      </p>
    </AuthLayout>
  );
}
