CREATE TABLE users (
    id UUID PRIMARY KEY,
    -- Siempre normalizado (sin espacios, en minúsculas) antes de guardar.
    email TEXT NOT NULL CHECK (email = lower(email) AND char_length(email) <= 254),
    password_hash TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT users_email_key UNIQUE (email)
);
