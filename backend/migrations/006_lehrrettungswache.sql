-- Lehrrettungswache: the internship catalog (internships, evaluation points), member
-- internships with their progress credits and prolongations, and the preceptor request workflow.

-- Catalog ---------------------------------------------------------------------------------

CREATE TABLE internships (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    name VARCHAR(255) NOT NULL UNIQUE,
    description TEXT,
    track_standby_hours BOOLEAN NOT NULL DEFAULT true,
    standby_hours INTEGER,
    standby_hours_extension INTEGER,
    track_incidents BOOLEAN NOT NULL DEFAULT false,
    incidents INTEGER,
    incidents_extension INTEGER,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT internships_standby_hours_non_negative CHECK (standby_hours IS NULL OR standby_hours >= 0),
    CONSTRAINT internships_standby_hours_extension_non_negative CHECK (standby_hours_extension IS NULL OR standby_hours_extension >= 0),
    CONSTRAINT internships_incidents_non_negative CHECK (incidents IS NULL OR incidents >= 0),
    CONSTRAINT internships_incidents_extension_non_negative CHECK (incidents_extension IS NULL OR incidents_extension >= 0)
);

CREATE TABLE evaluation_point_categories (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    name VARCHAR(255) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX idx_eval_point_categories_name_unique ON evaluation_point_categories (LOWER(name));

CREATE TABLE evaluation_points (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    category_id UUID NOT NULL REFERENCES evaluation_point_categories(id) ON DELETE RESTRICT,
    name VARCHAR(255) NOT NULL,
    description TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_evaluation_points_category_id ON evaluation_points(category_id);
CREATE UNIQUE INDEX idx_eval_points_category_name_unique ON evaluation_points (category_id, LOWER(name));

-- required_evaluation_count: evaluations needed to complete a mandatory point (set iff is_required).
CREATE TABLE internship_evaluation_points (
    internship_id UUID NOT NULL REFERENCES internships(id) ON DELETE CASCADE,
    evaluation_point_id UUID NOT NULL REFERENCES evaluation_points(id) ON DELETE CASCADE,
    is_required BOOLEAN NOT NULL DEFAULT false,
    required_evaluation_count INTEGER CHECK (required_evaluation_count IS NULL OR required_evaluation_count >= 1),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (internship_id, evaluation_point_id),
    CONSTRAINT internship_eval_points_required_count_consistency CHECK (
        (is_required = false AND required_evaluation_count IS NULL)
        OR (is_required = true AND required_evaluation_count IS NOT NULL)
    )
);

CREATE INDEX idx_internship_eval_points_internship_id ON internship_evaluation_points(internship_id);
CREATE INDEX idx_internship_eval_points_eval_point_id ON internship_evaluation_points(evaluation_point_id);

-- Member internships ----------------------------------------------------------------------

CREATE TABLE member_internships (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    internship_id UUID NOT NULL REFERENCES internships(id) ON DELETE RESTRICT,
    main_preceptor_user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    started_at DATE NOT NULL,
    completed_at DATE,
    status TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_member_internships_status CHECK (status IN ('active', 'completed', 'cancelled')),
    CONSTRAINT chk_member_internships_completed_after_start CHECK (completed_at IS NULL OR completed_at >= started_at)
);

CREATE INDEX idx_member_internships_status ON member_internships(status);
CREATE INDEX idx_member_internships_user_id ON member_internships(user_id);
CREATE INDEX idx_member_internships_internship_id ON member_internships(internship_id);
CREATE INDEX idx_member_internships_main_preceptor_user_id ON member_internships(main_preceptor_user_id);
CREATE UNIQUE INDEX idx_member_internships_active_user_internship
    ON member_internships (user_id, internship_id) WHERE status = 'active';

-- Approved progress credits (standby hours / incidents counted towards the requirement).
CREATE TABLE member_internship_completions (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    member_internship_id UUID NOT NULL REFERENCES member_internships(id) ON DELETE CASCADE,
    standby_hours_extension INTEGER NOT NULL DEFAULT 0,
    incidents_extension INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_member_internship_completions_standby_non_negative CHECK (standby_hours_extension >= 0),
    CONSTRAINT chk_member_internship_completions_incidents_non_negative CHECK (incidents_extension >= 0)
);

CREATE INDEX idx_member_internship_completions_member_id ON member_internship_completions(member_internship_id);

-- Manual prolongations that raise the requirement for one member internship.
CREATE TABLE member_internship_prolongations (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    member_internship_id UUID NOT NULL REFERENCES member_internships(id) ON DELETE CASCADE,
    standby_hours INTEGER NOT NULL DEFAULT 0,
    incidents INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_member_internship_prolongations_standby_non_negative CHECK (standby_hours >= 0),
    CONSTRAINT chk_member_internship_prolongations_incidents_non_negative CHECK (incidents >= 0)
);

CREATE INDEX idx_member_internship_prolongations_member_id ON member_internship_prolongations(member_internship_id);

-- Preceptor requests ----------------------------------------------------------------------

-- capture_mode: what the evaluation covers — roster shifts, interventions, or manual training.
CREATE TABLE internship_preceptor_requests (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    member_internship_id UUID NOT NULL REFERENCES member_internships(id) ON DELETE CASCADE,
    trainee_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    preceptor_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    status TEXT NOT NULL,
    capture_mode TEXT NOT NULL DEFAULT 'shifts',
    rejection_reason TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ,
    CONSTRAINT chk_internship_preceptor_requests_status CHECK (status IN ('pending', 'rejected', 'completed')),
    CONSTRAINT chk_internship_preceptor_requests_capture_mode CHECK (capture_mode IN ('shifts', 'interventions', 'training')),
    CONSTRAINT chk_internship_preceptor_requests_trainee_not_preceptor CHECK (trainee_user_id <> preceptor_user_id)
);

CREATE INDEX idx_ipr_trainee ON internship_preceptor_requests(trainee_user_id);
CREATE INDEX idx_ipr_preceptor_status ON internship_preceptor_requests(preceptor_user_id, status);
CREATE INDEX idx_ipr_member_internship ON internship_preceptor_requests(member_internship_id);

CREATE TABLE internship_preceptor_request_shifts (
    request_id UUID NOT NULL REFERENCES internship_preceptor_requests(id) ON DELETE CASCADE,
    roster_shift_id UUID NOT NULL REFERENCES roster_shifts(id) ON DELETE CASCADE,
    PRIMARY KEY (request_id, roster_shift_id)
);

CREATE INDEX idx_iprs_shift ON internship_preceptor_request_shifts(roster_shift_id);

CREATE TABLE internship_preceptor_request_interventions (
    request_id UUID NOT NULL REFERENCES internship_preceptor_requests(id) ON DELETE CASCADE,
    alarm_id UUID NOT NULL REFERENCES alarms(id) ON DELETE CASCADE,
    PRIMARY KEY (request_id, alarm_id)
);

CREATE INDEX idx_ipri_alarm ON internship_preceptor_request_interventions(alarm_id);

CREATE TABLE internship_preceptor_request_points (
    request_id UUID NOT NULL REFERENCES internship_preceptor_requests(id) ON DELETE CASCADE,
    evaluation_point_id UUID NOT NULL REFERENCES evaluation_points(id) ON DELETE CASCADE,
    PRIMARY KEY (request_id, evaluation_point_id)
);

CREATE TABLE internship_preceptor_request_evaluations (
    request_id UUID NOT NULL REFERENCES internship_preceptor_requests(id) ON DELETE CASCADE,
    evaluation_point_id UUID NOT NULL REFERENCES evaluation_points(id) ON DELETE CASCADE,
    stars SMALLINT NOT NULL,
    comment TEXT,
    PRIMARY KEY (request_id, evaluation_point_id),
    CONSTRAINT chk_ipre_stars CHECK (stars >= 1 AND stars <= 5)
);
