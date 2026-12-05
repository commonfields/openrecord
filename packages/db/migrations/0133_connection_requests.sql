-- A chat asking the person to connect something (a data provider's key, a Google
-- or Meta account) before the agent can go on. The card shows in the chat; the
-- key itself is saved through the provider's own encrypted connection, never here.
CREATE TABLE IF NOT EXISTS agent_connection_requests (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  account_id UUID NOT NULL,
  business_id UUID NOT NULL,
  channel TEXT NOT NULL CHECK(channel ~ '^[a-z][a-z0-9_]{1,40}$'),
  purpose TEXT NOT NULL CHECK(length(purpose) BETWEEN 5 AND 200),
  status TEXT NOT NULL DEFAULT 'PENDING' CHECK(status IN ('PENDING','CONNECTED','DECLINED')),
  created_by_user_id UUID NOT NULL REFERENCES users(id),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  answered_at TIMESTAMPTZ,
  FOREIGN KEY(account_id,business_id) REFERENCES businesses(account_id,id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS agent_connection_requests_open ON agent_connection_requests(business_id,channel) WHERE status='PENDING';

ALTER TABLE decision_feedback DROP CONSTRAINT IF EXISTS decision_feedback_kind_check;
ALTER TABLE decision_feedback ADD CONSTRAINT decision_feedback_kind_check CHECK (kind IN
  ('CAMPAIGN_PUBLICATION', 'CAMPAIGN_REVIEW', 'MARKETING_STRATEGY', 'AGENT_PROPOSAL', 'AGENT_DRAFT', 'GROWTH_OPPORTUNITY', 'WORDPRESS_CHANGE', 'WEBFLOW_CHANGE', 'GITHUB_CHANGE', 'ACCOUNT_ACTION', 'CONNECTION_REQUEST'));
