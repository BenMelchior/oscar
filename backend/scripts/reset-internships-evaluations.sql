-- Selective reset for internships / evaluations (testing).
--
-- Set via psql -v (1 = yes, 0 = no):
--   wipe_member   — member internships + evaluation requests (all statuses)
--   wipe_catalog  — internship templates, evaluation points, categories
--
-- Run via:
--   ./scripts/reset-internships-evaluations.sh
-- Or directly:
--   psql "$DATABASE_URL" -v ON_ERROR_STOP=1 \
--     -v wipe_member=1 -v wipe_catalog=0 \
--     -f backend/scripts/reset-internships-evaluations.sql

\set ON_ERROR_STOP on

BEGIN;

\if :wipe_member
DELETE FROM member_internships;
\endif

\if :wipe_catalog
DELETE FROM internship_evaluation_points;
DELETE FROM internships;
DELETE FROM evaluation_points;
DELETE FROM evaluation_point_categories;
\endif

COMMIT;
