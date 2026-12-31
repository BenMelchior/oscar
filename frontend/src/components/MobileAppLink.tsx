import { QRCodeSVG } from 'qrcode.react';
import { useInstance } from '@/lib/instance';

/**
 * `oscar://add-server?url=<web origin>`: opens the mobile app at its server step with this
 * instance filled in. The app resolves the web address to the API itself
 * (`/.well-known/oscar.json`) and the user still signs in there with email and code, so the
 * link carries nothing but the public address. The backend's `webUrl` is preferred over the
 * page origin because the app only accepts the address the backend confirms.
 */
export function mobileAppLink(webUrl: string | undefined): string {
  const origin = webUrl?.trim() || window.location.origin;
  return `oscar://add-server?url=${encodeURIComponent(origin)}`;
}

/** QR code for the phone's camera plus the same link to tap when already on the phone. */
export function MobileAppLink() {
  const { data: instance } = useInstance();
  const link = mobileAppLink(instance?.webUrl);

  return (
    <div className="flex flex-col items-center gap-4 sm:flex-row sm:items-start">
      <div className="shrink-0 rounded-xl bg-white p-3">
        <QRCodeSVG value={link} size={132} marginSize={0} title="Diese Instanz in der Oscar-App hinzufügen" />
      </div>
      <div className="space-y-2 text-sm text-muted-foreground">
        <p>
          Scanne den Code mit der Kamera deines Telefons. Die Oscar-App öffnet sich mit dieser
          Instanz; angemeldet wirst du dort mit E-Mail und Code.
        </p>
        <p>
          Auf dem Telefon selbst:{' '}
          <a href={link} className="font-medium text-primary underline">
            In der App hinzufügen
          </a>
        </p>
      </div>
    </div>
  );
}
