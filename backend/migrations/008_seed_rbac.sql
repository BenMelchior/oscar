-- RBAC seed: every permission, the system roles, the system groups and their grants.
-- Roles attach only to groups. The admin role holds every permission listed here; when you add
-- a permission in a later migration, grant it to admin there as well.

INSERT INTO permissions (name, description) VALUES
    -- Self-service
    ('self:read', 'View own profile'),
    ('self:update', 'Update own profile'),
    -- Users, groups, roles, entities, audit
    ('users:create', 'Create new users'),
    ('users:read', 'View user information'),
    ('users:update', 'Update user information'),
    ('users:delete', 'Delete users'),
    ('users:activate', 'Activate inactive member accounts'),
    ('groups:read', 'View groups and their user assignments'),
    ('groups:create', 'Create new groups'),
    ('groups:update', 'Update group details'),
    ('groups:delete', 'Delete groups'),
    ('groups:manage_users', 'Add/remove users from groups'),
    ('groups:manage_roles', 'Assign/remove roles on groups'),
    ('roles:create', 'Create new roles'),
    ('roles:read', 'View roles'),
    ('roles:update', 'Update roles'),
    ('roles:delete', 'Delete roles'),
    ('roles:manage_permissions', 'Assign/remove permissions from roles'),
    ('entities:read', 'View entities and their user assignments'),
    ('entities:update', 'Update entity details'),
    ('entities:delete', 'Delete entities'),
    ('entities:manage_users', 'Assign/remove users from entities'),
    ('audit_logs:read', 'View audit log entries'),
    -- Alarms / interventions
    ('alarms:see_own', 'View interventions where the member was on the called roster'),
    ('alarms:see_all', 'View all interventions'),
    ('alarms:view_details', 'View full intervention details (detail page, location, maps)'),
    ('alarms:subscribe_interventions', 'Subscribe to intervention notifications (push, frontend, mail) for primary-entity rosters'),
    -- Rosters
    ('rosters:read', 'View roster schedules'),
    ('rosters:view_all', 'View all units across all entities'),
    ('rosters:view_member_shifts', 'Search members and view their current and upcoming roster shifts'),
    -- Lehrrettungswache catalog
    ('internships:read', 'View internships'),
    ('internships:create', 'Create internships'),
    ('internships:update', 'Update internships'),
    ('internships:delete', 'Delete internships'),
    ('internships:manage_evaluation_points', 'Assign evaluation points to internships'),
    ('evaluation_points:read', 'View evaluation points'),
    ('evaluation_points:create', 'Create evaluation points'),
    ('evaluation_points:update', 'Update evaluation points'),
    ('evaluation_points:delete', 'Delete evaluation points'),
    ('evaluation_point_categories:read', 'View evaluation point categories'),
    ('evaluation_point_categories:create', 'Create evaluation point categories'),
    ('evaluation_point_categories:update', 'Update evaluation point categories'),
    ('evaluation_point_categories:delete', 'Delete evaluation point categories'),
    ('lehrrettungswache:export', 'Export the Lehrrettungswache catalog as JSON'),
    ('lehrrettungswache:import', 'Import the Lehrrettungswache catalog from JSON'),
    -- Member internships and evaluation requests
    ('member_internships:read', 'View member internships'),
    ('member_internships:create', 'Create member internships'),
    ('member_internships:update', 'Update member internships'),
    ('internship_requests:self', 'Create and view own internship preceptor requests; respond as preceptor'),
    ('internship_requests:read_all', 'View all internship evaluation requests'),
    ('internship_preceptor', 'Praxisbewertungsanfragen als Praxisbegleiter bearbeiten'),
    ('internship_shift_companion', 'Gelegentliche Begleitung von Praktikanten auf Schicht'),
    -- Calendars, kiosk, integrations
    ('calendars:read', 'View shared calendars on the overview page and in the mobile app'),
    ('calendars:manage', 'Create and delete calendars and manage which groups may read or write them'),
    ('kiosk_displays:manage', 'Create and manage kiosk display pages'),
    ('integrations:home_assistant', 'Issue and manage Home Assistant integration tokens');

INSERT INTO roles (name, description, is_system) VALUES
    ('admin', 'Full system access', true),
    ('user', 'Standard user access', true),
    ('chef_de_section', 'Chef de section: Einsatzbenachrichtigungen fuer alle Dienstplaene der primaeren Einheit konfigurieren', true),
    ('chef_unite_formation', 'Leiter der Ausbildungseinheit: Lehrrettungswache verwalten, Benutzer/Gruppen einsehen, Gruppenmitgliedschaften pflegen', true),
    ('chef_unite_administratif', 'Leiter der Verwaltungseinheit: Benutzer und Gruppen vollstaendig verwalten, Praktika und Bewertungen einsehen', true),
    ('internship_preceptor', 'Kann Praxisbewertungsanfragen als Praxisbegleiter bearbeiten', true),
    ('internship_shift_companion', 'Darf gelegentlich mit Praktikanten auf Schicht arbeiten', true),
    ('roster_manager', 'Kann alle Dienstplan-Funktionen verwalten', true);

-- Role grants -----------------------------------------------------------------------------

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r CROSS JOIN permissions p WHERE r.name = 'admin';

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN (VALUES
    ('user', 'self:read'),
    ('user', 'self:update'),
    ('user', 'alarms:see_own'),
    ('user', 'rosters:read'),
    ('user', 'calendars:read'),
    ('user', 'internship_requests:self'),

    ('chef_de_section', 'alarms:see_all'),
    ('chef_de_section', 'alarms:view_details'),
    ('chef_de_section', 'alarms:subscribe_interventions'),
    ('chef_de_section', 'rosters:read'),

    ('chef_unite_formation', 'users:read'),
    ('chef_unite_formation', 'groups:read'),
    ('chef_unite_formation', 'groups:manage_users'),
    ('chef_unite_formation', 'internships:read'),
    ('chef_unite_formation', 'internships:create'),
    ('chef_unite_formation', 'internships:update'),
    ('chef_unite_formation', 'internships:delete'),
    ('chef_unite_formation', 'internships:manage_evaluation_points'),
    ('chef_unite_formation', 'evaluation_points:read'),
    ('chef_unite_formation', 'evaluation_points:create'),
    ('chef_unite_formation', 'evaluation_points:update'),
    ('chef_unite_formation', 'evaluation_points:delete'),
    ('chef_unite_formation', 'evaluation_point_categories:read'),
    ('chef_unite_formation', 'evaluation_point_categories:create'),
    ('chef_unite_formation', 'evaluation_point_categories:update'),
    ('chef_unite_formation', 'evaluation_point_categories:delete'),
    ('chef_unite_formation', 'member_internships:read'),
    ('chef_unite_formation', 'member_internships:create'),
    ('chef_unite_formation', 'member_internships:update'),
    ('chef_unite_formation', 'lehrrettungswache:export'),
    ('chef_unite_formation', 'lehrrettungswache:import'),

    ('chef_unite_administratif', 'users:read'),
    ('chef_unite_administratif', 'users:create'),
    ('chef_unite_administratif', 'users:update'),
    ('chef_unite_administratif', 'users:delete'),
    ('chef_unite_administratif', 'users:activate'),
    ('chef_unite_administratif', 'groups:read'),
    ('chef_unite_administratif', 'groups:create'),
    ('chef_unite_administratif', 'groups:update'),
    ('chef_unite_administratif', 'groups:delete'),
    ('chef_unite_administratif', 'groups:manage_users'),
    ('chef_unite_administratif', 'groups:manage_roles'),
    ('chef_unite_administratif', 'internships:read'),
    ('chef_unite_administratif', 'member_internships:read'),
    ('chef_unite_administratif', 'internship_requests:read_all'),

    ('internship_preceptor', 'internship_preceptor'),
    ('internship_preceptor', 'users:activate'),

    ('internship_shift_companion', 'internship_shift_companion'),

    ('roster_manager', 'rosters:read'),
    ('roster_manager', 'rosters:view_all'),
    ('roster_manager', 'rosters:view_member_shifts')
) AS grants(role_name, permission_name) ON grants.role_name = r.name
JOIN permissions p ON p.name = grants.permission_name;

-- System groups ---------------------------------------------------------------------------

INSERT INTO groups (name, description, is_system) VALUES
    ('Administratoren', 'Benutzer in dieser Gruppe haben vollen administrativen Zugriff', true),
    ('Mitglieder', 'Standardgruppe: normale Benutzerrechte', true),
    ('Chef de section', 'Systemgruppe: Einsatzleiter der Feuerwehrfahrzeuge', true),
    ('Unité de formation', 'Obergruppe für Praxisbegleiter und Schichtbegleiter', true),
    ('Unité administratif', 'Obergruppe fuer administrative Rollen', true);

INSERT INTO groups (name, description, is_system, parent_id)
SELECT child.name, child.description, true, parent.id
FROM (VALUES
    ('Unité de formation', 'Chef d''Unité formation', 'Systemgruppe: Leitung der Ausbildungseinheit'),
    ('Unité de formation', 'Praxisbegleiter', 'Systemgruppe: Praxisbegleitung und Bewertungsanfragen'),
    ('Unité de formation', 'Schichtbegleiter', 'Systemgruppe: gelegentliche Begleitung auf Schicht'),
    ('Unité administratif', 'Chef d''Unité administratif', 'Systemgruppe: Leitung der Verwaltungseinheit'),
    ('Unité administratif', 'Dienstpläne', 'Systemgruppe fuer Dienstplan-Management')
) AS child(parent_name, name, description)
JOIN groups parent ON parent.name = child.parent_name AND parent.parent_id IS NULL;

INSERT INTO group_roles (group_id, role_id)
SELECT g.id, r.id
FROM (VALUES
    ('Administratoren', 'admin'),
    ('Mitglieder', 'user'),
    ('Chef de section', 'chef_de_section'),
    ('Chef d''Unité formation', 'chef_unite_formation'),
    ('Chef d''Unité administratif', 'chef_unite_administratif'),
    ('Praxisbegleiter', 'internship_preceptor'),
    ('Schichtbegleiter', 'internship_shift_companion'),
    ('Dienstpläne', 'roster_manager')
) AS link(group_name, role_name)
JOIN groups g ON g.name = link.group_name AND g.is_system
JOIN roles r ON r.name = link.role_name;
