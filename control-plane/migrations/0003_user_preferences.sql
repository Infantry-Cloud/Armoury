-- Per-user preferences (Story 1.5): the theme and the single-key-shortcut switch.
CREATE TABLE public.user_preferences (
    user_id text PRIMARY KEY,
    theme text NOT NULL CHECK (theme IN ('light', 'dark')),
    single_key_shortcuts boolean NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now()
);

COMMENT ON TABLE public.user_preferences IS 'User preferences: operational, not evidence.';
