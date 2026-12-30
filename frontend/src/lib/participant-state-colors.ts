import type { ParticipantState } from "@/lib/activities-api";

/** Text colors per answer: green Anwesend, orange Abgemeldet, red Abwesend. */
export const PARTICIPANT_STATE_TEXT: Record<ParticipantState, string> = {
  present: "text-emerald-700 dark:text-emerald-400",
  excused: "text-orange-700 dark:text-orange-400",
  absent: "text-red-700 dark:text-red-400",
};
