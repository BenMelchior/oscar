import { useQuery } from "@tanstack/react-query";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { fetchEntities, fetchGroups } from "@/lib/admin-api";
import { fetchMe } from "@/lib/auth";
import { VEHICLES_ASSIGN_BACKUP_GROUP_PERMISSION } from "@/lib/route-guards";
import type { VehicleFormValues } from "@/lib/vehicle-form";

const SELECT_CLASS =
  "mt-1.5 flex h-10 w-full rounded-xl border border-input bg-background px-3 py-2 text-sm ring-offset-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background";

export function VehicleFormFields({
  idPrefix,
  values,
  onChange,
}: {
  idPrefix: string;
  values: VehicleFormValues;
  onChange: (values: VehicleFormValues) => void;
}) {
  // Same keys as /admin/entities and /admin/groups so the pages share one cache entry.
  const { data: entities = [] } = useQuery({
    queryKey: ["admin", "entities"],
    queryFn: fetchEntities,
  });
  const { data: groups = [] } = useQuery({
    queryKey: ["admin", "groups"],
    queryFn: fetchGroups,
  });
  const { data: me } = useQuery({ queryKey: ["me"], queryFn: fetchMe });
  // The backend refuses system groups and needs alarms:view_details to set the group.
  const canAssignBackupGroup =
    me?.permissions?.includes(VEHICLES_ASSIGN_BACKUP_GROUP_PERMISSION) ?? false;
  const selectableGroups = groups.filter(
    (g) => !g.isSystem || g.id === values.backupGroupId,
  );
  const sortedGroups = [...selectableGroups].sort((a, b) =>
    (a.parentName ? `${a.parentName} / ${a.name}` : a.name).localeCompare(
      b.parentName ? `${b.parentName} / ${b.name}` : b.name,
    ),
  );

  const set = (field: keyof VehicleFormValues) => (value: string) =>
    onChange({ ...values, [field]: value });

  return (
    <div className="space-y-4">
      <div>
        <Label htmlFor={`${idPrefix}-name`}>Name *</Label>
        <Input
          id={`${idPrefix}-name`}
          value={values.name}
          onChange={(e) => set("name")(e.target.value)}
          maxLength={100}
          required
        />
        <p className="mt-1 text-xs text-muted-foreground">
          Muss dem alarmierten Einsatzmittel entsprechen (Groß-/Kleinschreibung
          egal).
        </p>
      </div>
      <div className="grid gap-4 sm:grid-cols-2">
        <div>
          <Label htmlFor={`${idPrefix}-vehicle-name`}>Fahrzeug</Label>
          <Input
            id={`${idPrefix}-vehicle-name`}
            value={values.vehicleName}
            onChange={(e) => set("vehicleName")(e.target.value)}
            maxLength={100}
          />
        </div>
        <div>
          <Label htmlFor={`${idPrefix}-registration`}>Kennzeichen</Label>
          <Input
            id={`${idPrefix}-registration`}
            value={values.vehicleRegistration}
            onChange={(e) => set("vehicleRegistration")(e.target.value)}
            maxLength={50}
          />
        </div>
        <div>
          <Label htmlFor={`${idPrefix}-type`}>Typ</Label>
          <Input
            id={`${idPrefix}-type`}
            value={values.vehicleType}
            onChange={(e) => set("vehicleType")(e.target.value)}
            maxLength={50}
          />
        </div>
        <div>
          <Label htmlFor={`${idPrefix}-portal`}>Portalname</Label>
          <Input
            id={`${idPrefix}-portal`}
            value={values.vehiclePortalName}
            onChange={(e) => set("vehiclePortalName")(e.target.value)}
            maxLength={100}
          />
        </div>
      </div>
      <div>
        <Label htmlFor={`${idPrefix}-entity`}>Entity</Label>
        <select
          id={`${idPrefix}-entity`}
          className={SELECT_CLASS}
          value={values.entityId}
          onChange={(e) => set("entityId")(e.target.value)}
        >
          <option value="">Keine</option>
          {entities.map((entity) => (
            <option key={entity.id} value={entity.id}>
              {entity.name}
            </option>
          ))}
        </select>
      </div>
      <div>
        <Label htmlFor={`${idPrefix}-backup-group`}>Backup-Gruppe</Label>
        <select
          id={`${idPrefix}-backup-group`}
          className={SELECT_CLASS}
          value={values.backupGroupId}
          onChange={(e) => set("backupGroupId")(e.target.value)}
          disabled={!canAssignBackupGroup}
        >
          <option value="">Keine</option>
          {sortedGroups.map((group) => (
            <option key={group.id} value={group.id}>
              {group.parentName
                ? `${group.parentName} / ${group.name}`
                : group.name}
            </option>
          ))}
        </select>
        <p className="mt-1 text-xs text-muted-foreground">
          {canAssignBackupGroup
            ? "Wird bei jedem neuen Einsatz dieses Fahrzeugs um Rückmeldung gebeten. Ohne Gruppe wird niemand benachrichtigt."
            : "Zum Zuweisen der Backup-Gruppe ist die Berechtigung alarms:view_details nötig."}
        </p>
      </div>
    </div>
  );
}
