CREATE TABLE users (
    id UUID PRIMARY KEY,
    -- Siempre normalizado (sin espacios, en minúsculas) antes de guardar.
    email TEXT NOT NULL CHECK (email = lower(email) AND char_length(email) <= 254),
    password_hash TEXT NOT NULL,
    -- Sube con cada cambio de contraseña e invalida las sesiones y enlaces anteriores.
    session_version INTEGER NOT NULL DEFAULT 1,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT users_email_key UNIQUE (email)
);
