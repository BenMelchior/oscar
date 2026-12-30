export const INTERNSHIP_CAPTURE_TRACKING_ERROR =
  'Mindestens eine Erfassungsart (Bereitschaftsstunden oder Einsätze) muss aktiv sein.';

export type InternshipCaptureMode = 'shifts' | 'interventions';

export function isInternshipCaptureTrackingValid(
  trackStandbyHours: boolean,
  trackIncidents: boolean
): boolean {
  return trackStandbyHours || trackIncidents;
}

export function internshipRequiresCaptureChoice(
  trackStandbyHours: boolean,
  trackIncidents: boolean
): boolean {
  return trackStandbyHours && trackIncidents;
}

export function isCaptureModeAllowedForInternship(
  captureMode: InternshipCaptureMode,
  trackStandbyHours: boolean,
  trackIncidents: boolean
): boolean {
  if (captureMode === 'shifts') return trackStandbyHours;
  return trackIncidents;
}

export function resolveDefaultCaptureMode(
  trackStandbyHours: boolean,
  trackIncidents: boolean
): InternshipCaptureMode {
  if (trackStandbyHours) return 'shifts';
  if (trackIncidents) return 'interventions';
  return 'shifts';
}

export function canDisableInternshipCaptureTracking(
  trackStandbyHours: boolean,
  trackIncidents: boolean,
  disabling: 'standby' | 'incidents'
): boolean {
  if (disabling === 'standby') {
    return trackIncidents;
  }
  return trackStandbyHours;
}
