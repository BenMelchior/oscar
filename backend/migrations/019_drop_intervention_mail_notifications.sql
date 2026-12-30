-- Drop the intervention notification email channel. New alarms notify through push (Web Push,
-- APNs, FCM) and the in-app notification only. Email-only subscriptions would be all-false after
-- the drop and deliver nothing, so they are deleted; those subscribers go silent by decision.
DELETE FROM user_intervention_notification_subscriptions
    WHERE NOT push_enabled AND NOT frontend_enabled;
ALTER TABLE user_intervention_notification_subscriptions DROP COLUMN IF EXISTS mail_enabled;
UPDATE permissions
    SET description = 'Subscribe to intervention notifications (push, frontend) for primary-entity rosters'
    WHERE name = 'alarms:subscribe_interventions';
