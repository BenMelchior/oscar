-- Entities (fire stations / organisations), units and the rosters imported from roster mail.

CREATE TABLE entities (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    name VARCHAR(255) NOT NULL UNIQUE,
    is_primary BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- At most one primary entity.
CREATE UNIQUE INDEX idx_entities_single_primary ON entities ((1)) WHERE is_primary = true;

CREATE TABLE user_entities (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    entity_id UUID NOT NULL REFERENCES entities(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, entity_id)
);

CREATE INDEX idx_user_entities_user_id ON user_entities(user_id);
CREATE INDEX idx_user_entities_entity_id ON user_entities(entity_id);

CREATE TABLE units (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    entity_id UUID REFERENCES entities(id) ON DELETE SET NULL,
    name VARCHAR(100) NOT NULL UNIQUE,
    roster_type VARCHAR(50),
    exclusif BOOLEAN NOT NULL DEFAULT false,
    optional_group VARCHAR(100),
    backup_group VARCHAR(100),
    use_backup_when JSONB,
    vehicle_name VARCHAR(100),
    vehicle_registration VARCHAR(50),
    vehicle_portal_name VARCHAR(100),
    vehicle_type VARCHAR(50),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_units_entity_id ON units(entity_id);

CREATE TABLE roster_shifts (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    unit_id UUID NOT NULL REFERENCES units(id) ON DELETE CASCADE,
    start_at TIMESTAMPTZ NOT NULL,
    end_at TIMESTAMPTZ NOT NULL,
    status VARCHAR(20) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (unit_id, start_at, end_at)
);

CREATE INDEX idx_roster_shifts_unit_id ON roster_shifts(unit_id);
CREATE INDEX idx_roster_shifts_start_at ON roster_shifts(start_at);
CREATE INDEX idx_roster_shifts_end_at ON roster_shifts(end_at);

CREATE TABLE roster_assignments (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    roster_shift_id UUID NOT NULL REFERENCES roster_shifts(id) ON DELETE CASCADE,
    position_name VARCHAR(100) NOT NULL,
    position_order SMALLINT NOT NULL DEFAULT 0,
    user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    as_professional BOOLEAN,
    is_barracked BOOLEAN,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_roster_assignments_shift_id ON roster_assignments(roster_shift_id);
CREATE INDEX idx_roster_assignments_user_id ON roster_assignments(user_id) WHERE user_id IS NOT NULL;

CREATE TABLE roster_imports (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    source_filename VARCHAR(255) NOT NULL,
    unit_id UUID NOT NULL REFERENCES units(id) ON DELETE CASCADE,
    imported_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    shift_count INT NOT NULL DEFAULT 0,
    status VARCHAR(20) NOT NULL DEFAULT 'success'
);

CREATE INDEX idx_roster_imports_unit_id ON roster_imports(unit_id);
CREATE INDEX idx_roster_imports_imported_at ON roster_imports(imported_at);
