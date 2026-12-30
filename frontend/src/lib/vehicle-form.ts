import type { Vehicle, VehicleInput } from "@/lib/admin-api";

/** Form state of a manual vehicle: every field as a string, '' = empty. */
export interface VehicleFormValues {
  name: string;
  vehicleName: string;
  vehicleRegistration: string;
  vehiclePortalName: string;
  vehicleType: string;
  entityId: string;
  backupGroupId: string;
}

export const EMPTY_VEHICLE_FORM: VehicleFormValues = {
  name: "",
  vehicleName: "",
  vehicleRegistration: "",
  vehiclePortalName: "",
  vehicleType: "",
  entityId: "",
  backupGroupId: "",
};

export function vehicleFormValues(vehicle: Vehicle): VehicleFormValues {
  return {
    name: vehicle.name,
    vehicleName: vehicle.vehicleName ?? "",
    vehicleRegistration: vehicle.vehicleRegistration ?? "",
    vehiclePortalName: vehicle.vehiclePortalName ?? "",
    vehicleType: vehicle.vehicleType ?? "",
    entityId: vehicle.entityId ?? "",
    backupGroupId: vehicle.backupGroupId ?? "",
  };
}

function orNull(value: string): string | null {
  const trimmed = value.trim();
  return trimmed ? trimmed : null;
}

/** Full body for POST and PATCH: empty fields are sent as null, which clears them. */
export function vehicleInput(values: VehicleFormValues): VehicleInput {
  return {
    name: values.name.trim(),
    vehicleName: orNull(values.vehicleName),
    vehicleRegistration: orNull(values.vehicleRegistration),
    vehiclePortalName: orNull(values.vehiclePortalName),
    vehicleType: orNull(values.vehicleType),
    entityId: values.entityId || null,
    backupGroupId: values.backupGroupId || null,
  };
}
