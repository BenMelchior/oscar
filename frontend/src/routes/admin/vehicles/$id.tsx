import { useState, type ReactNode } from "react";
import { Link, useNavigate, useParams } from "@tanstack/react-router";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AppLayout } from "@/components/AppLayout";
import { PageHeader } from "@/components/PageHeader";
import { VehicleFormFields } from "@/components/admin/VehicleFormFields";
import {
  vehicleFormValues,
  vehicleInput,
  type VehicleFormValues,
} from "@/lib/vehicle-form";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  deleteVehicle,
  fetchVehicle,
  updateVehicle,
  vehicleKeys,
  type VehicleDetail,
} from "@/lib/admin-api";
import { fetchMe } from "@/lib/auth";
import { VEHICLES_MANAGE_PERMISSION } from "@/lib/route-guards";
import { VehicleSourceBadge } from "@/routes/admin/vehicles/index";
import { ArrowLeft, Info, Loader2, Pencil, Trash2 } from "lucide-react";

function formatDateTime(iso: string | null): string {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "—";
  return d.toLocaleString("de-DE", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function DetailCard({
  title,
  children,
}: {
  title: string;
  children: ReactNode;
}) {
  return (
    <Card>
      <CardHeader className="pb-3">
        <CardTitle className="text-base">{title}</CardTitle>
      </CardHeader>
      <CardContent>
        <dl className="grid grid-cols-[minmax(0,auto)_minmax(0,1fr)] gap-x-4 gap-y-2 text-sm">
          {children}
        </dl>
      </CardContent>
    </Card>
  );
}

function Row({ label, value }: { label: string; value: ReactNode }) {
  return (
    <>
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="min-w-0 break-words">{value ?? "—"}</dd>
    </>
  );
}

/** Mounted per open, so the form starts from the vehicle as it is now. */
function EditVehicleDialog({
  vehicle,
  onClose,
}: {
  vehicle: VehicleDetail;
  onClose: () => void;
}) {
  const [values, setValues] = useState<VehicleFormValues>(() =>
    vehicleFormValues(vehicle),
  );
  const queryClient = useQueryClient();

  const updateMut = useMutation({
    mutationFn: () => {
      if (!values.name.trim()) throw new Error("Name erforderlich");
      return updateVehicle(vehicle.id, vehicleInput(values));
    },
    onSuccess: (updated) => {
      queryClient.setQueryData(vehicleKeys.detail(updated.id), updated);
      void queryClient.invalidateQueries({ queryKey: vehicleKeys.all });
      onClose();
    },
  });

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Fahrzeug bearbeiten</DialogTitle>
        </DialogHeader>
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            updateMut.mutate();
          }}
        >
          <VehicleFormFields
            idPrefix="vehicle-edit"
            values={values}
            onChange={setValues}
          />
          {updateMut.isError ? (
            <p className="text-sm text-destructive" role="alert">
              {updateMut.error instanceof Error
                ? updateMut.error.message
                : "Fehler"}
            </p>
          ) : null}
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              Abbrechen
            </Button>
            <Button type="submit" disabled={updateMut.isPending}>
              {updateMut.isPending && (
                <Loader2 className="mr-2 h-4 w-4 animate-spin" />
              )}
              Speichern
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

export function AdminVehicleDetailPage() {
  const params = useParams({ strict: false, shouldThrow: false });
  const id = params?.id ?? "";
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [editOpen, setEditOpen] = useState(false);
  const [deleteOpen, setDeleteOpen] = useState(false);

  const {
    data: vehicle,
    isLoading,
    error,
  } = useQuery({
    queryKey: vehicleKeys.detail(id),
    queryFn: () => fetchVehicle(id),
    enabled: !!id,
  });
  const { data: me } = useQuery({ queryKey: ["me"], queryFn: fetchMe });
  const canManage =
    me?.permissions?.includes(VEHICLES_MANAGE_PERMISSION) ?? false;
  const editable = canManage && vehicle?.source === "manual";

  const deleteMut = useMutation({
    mutationFn: () => deleteVehicle(id),
    onSuccess: () => {
      queryClient.removeQueries({ queryKey: vehicleKeys.detail(id) });
      void queryClient.invalidateQueries({ queryKey: vehicleKeys.all });
      void navigate({ to: "/admin/vehicles" });
    },
  });

  return (
    <AppLayout>
      <div className="space-y-6">
        <Button variant="ghost" size="sm" asChild>
          <Link to="/admin/vehicles">
            <ArrowLeft className="mr-2 h-4 w-4" />
            Fahrzeuge
          </Link>
        </Button>

        {isLoading ? (
          <div className="flex items-center gap-2 text-muted-foreground">
            <Loader2 className="h-5 w-5 animate-spin" />
            Laden …
          </div>
        ) : error || !vehicle ? (
          <p className="text-destructive">
            {error instanceof Error ? error.message : "Fahrzeug nicht gefunden"}
          </p>
        ) : (
          <>
            <PageHeader
              title={vehicle.name}
              action={
                editable ? (
                  <div className="flex gap-2">
                    <Button variant="outline" onClick={() => setEditOpen(true)}>
                      <Pencil className="mr-2 h-4 w-4" />
                      Bearbeiten
                    </Button>
                    <Button
                      variant="destructive"
                      onClick={() => setDeleteOpen(true)}
                    >
                      <Trash2 className="mr-2 h-4 w-4" />
                      Löschen
                    </Button>
                  </div>
                ) : null
              }
            />

            {vehicle.source === "roster" ? (
              <Alert variant="info" className="flex items-center gap-2">
                <Info className="h-4 w-4 shrink-0" />
                Wird aus dem Roster-Export gepflegt
              </Alert>
            ) : null}

            <div className="grid gap-4 lg:grid-cols-3">
              <DetailCard title="Fahrzeug">
                <Row
                  label="Quelle"
                  value={<VehicleSourceBadge source={vehicle.source} />}
                />
                <Row label="Fahrzeug" value={vehicle.vehicleName} />
                <Row label="Kennzeichen" value={vehicle.vehicleRegistration} />
                <Row label="Typ" value={vehicle.vehicleType} />
                <Row label="Portalname" value={vehicle.vehiclePortalName} />
                {vehicle.source === "roster" ? (
                  <Row label="Einheitentyp" value={vehicle.unitType} />
                ) : null}
              </DetailCard>
              <DetailCard title="Zuordnung">
                <Row label="Entity" value={vehicle.entityName} />
                <Row label="Backup-Gruppe" value={vehicle.backupGroupName} />
                {vehicle.source === "roster" ? (
                  <>
                    <Row
                      label="Optionale Gruppe"
                      value={vehicle.optionalGroupName}
                    />
                    <Row
                      label="Backup bei"
                      value={
                        vehicle.useBackupWhen?.length
                          ? vehicle.useBackupWhen.join(", ")
                          : "INCOMPLETE, EMPTY (Standard)"
                      }
                    />
                  </>
                ) : (
                  <Row label="Backup bei" value="Jedem neuen Einsatz" />
                )}
              </DetailCard>
              <DetailCard title="Aktivität">
                <Row label="Schichten" value={vehicle.shiftCount} />
                <Row label="Einsätze" value={vehicle.interventionCount} />
                <Row
                  label="Letzter Einsatz"
                  value={formatDateTime(vehicle.lastInterventionAt)}
                />
                <Row
                  label="Angelegt"
                  value={formatDateTime(vehicle.createdAt)}
                />
                <Row
                  label="Geändert"
                  value={formatDateTime(vehicle.updatedAt)}
                />
              </DetailCard>
            </div>

            {editable && editOpen ? (
              <EditVehicleDialog
                vehicle={vehicle}
                onClose={() => setEditOpen(false)}
              />
            ) : null}

            <Dialog
              open={editable && deleteOpen}
              onOpenChange={(open) => {
                setDeleteOpen(open);
                if (!open) deleteMut.reset();
              }}
            >
              <DialogContent>
                <DialogHeader>
                  <DialogTitle>Fahrzeug löschen</DialogTitle>
                  <DialogDescription>
                    Soll &quot;{vehicle.name}&quot; wirklich gelöscht werden?
                    Die Einsätze bleiben in der Einsatzliste, das Fahrzeug
                    verschwindet aber aus der Statistik pro Einheit.
                  </DialogDescription>
                </DialogHeader>
                {deleteMut.isError ? (
                  <p className="text-sm text-destructive" role="alert">
                    {deleteMut.error instanceof Error
                      ? deleteMut.error.message
                      : "Fehler"}
                  </p>
                ) : null}
                <DialogFooter>
                  <Button
                    variant="outline"
                    onClick={() => setDeleteOpen(false)}
                  >
                    Abbrechen
                  </Button>
                  <Button
                    variant="destructive"
                    disabled={deleteMut.isPending}
                    onClick={() => deleteMut.mutate()}
                  >
                    {deleteMut.isPending && (
                      <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                    )}
                    Löschen
                  </Button>
                </DialogFooter>
              </DialogContent>
            </Dialog>
          </>
        )}
      </div>
    </AppLayout>
  );
}
