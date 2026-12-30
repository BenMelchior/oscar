import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type { EditScope } from "@/lib/calendars-api";

/** Asks which occurrences of a series an edit or delete should apply to. */
export function RecurringScopeDialog({
  open,
  action,
  onChoose,
  onCancel,
}: {
  open: boolean;
  action: "save" | "delete";
  onChoose: (scope: EditScope) => void;
  onCancel: () => void;
}) {
  const verb = action === "delete" ? "löschen" : "ändern";
  return (
    <Dialog open={open} onOpenChange={(v) => !v && onCancel()}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Wiederholenden Termin {verb}</DialogTitle>
        </DialogHeader>
        <p className="text-sm text-muted-foreground">
          Welche Termine der Serie sollen{" "}
          {verb === "löschen" ? "gelöscht" : "geändert"} werden?
        </p>
        <div className="grid gap-2">
          <Button
            variant="outline"
            className="justify-start"
            onClick={() => onChoose("this")}
          >
            Nur dieser Termin
          </Button>
          <Button
            variant="outline"
            className="justify-start"
            onClick={() => onChoose("following")}
          >
            Dieser und alle folgenden
          </Button>
          <Button
            variant="outline"
            className="justify-start"
            onClick={() => onChoose("all")}
          >
            Alle Termine der Serie
          </Button>
        </div>
        {action === "save" ? (
          <p className="text-xs text-muted-foreground">
            „Alle Termine" setzt einzeln geänderte Termine der Serie zurück.
          </p>
        ) : null}
        <div className="flex justify-end">
          <Button variant="ghost" onClick={onCancel}>
            Abbrechen
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
