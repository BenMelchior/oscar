/** Mirrors backend AVATAR_MAX_UPLOAD_BYTES (handlers/auth.rs). */
export const MAX_AVATAR_BYTES = 5 * 1024 * 1024;

const ALLOWED_AVATAR_TYPES = new Set([
  'image/jpeg',
  'image/png',
  'image/webp',
  'image/gif',
]);

/** Max edge before decode on the server (avatar_image.rs). */
const MAX_AVATAR_EDGE = 4096;

/** Client-side checks before upload (F13); backend re-validates. */
export async function validateAvatarFile(file: File): Promise<string | null> {
  if (!ALLOWED_AVATAR_TYPES.has(file.type)) {
    return 'Nur JPEG, PNG, WebP oder GIF sind erlaubt.';
  }
  if (file.size > MAX_AVATAR_BYTES) {
    return 'Datei zu groß (max. 5 MB).';
  }
  if (file.size === 0) {
    return 'Leere Datei.';
  }

  try {
    const bitmap = await createImageBitmap(file);
    const { width, height } = bitmap;
    bitmap.close();
    if (width > MAX_AVATAR_EDGE || height > MAX_AVATAR_EDGE) {
      return `Bildauflösung zu groß (max. ${MAX_AVATAR_EDGE} px pro Kante).`;
    }
  } catch {
    return 'Bild konnte nicht gelesen werden.';
  }

  return null;
}
