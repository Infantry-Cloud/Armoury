//! Test databases and logins with the chart's rights, a migrated `Store` and stored session rows.
//! `Database::create` is the rights list that the chart documentation must match.

use sqlx::{
    AssertSqlSafe, ConnectOptions, PgConnection, PgPool, postgres::PgConnectOptions, query as sql,
};

use super::{Settings, TestResult, nanos, s3_stub::S3Stub, secret};

/// How long `armoury migrate` may run in a test before it is killed as hung; not an assertion.
/// NOTE: a CI test database under load runs one statement per 1 to 2.5 s, so a migration took over 120 s.
pub const MIGRATE_LIMIT: std::time::Duration = std::time::Duration::from_secs(300);

/// A drop waits up to 10 s for the last connection to end.
const DROP_ATTEMPTS: u32 = 40;
const DROP_PAUSE: std::time::Duration = std::time::Duration::from_millis(250);
/// The SQLSTATE of `DROP DATABASE` while another session uses the database.
const OBJECT_IN_USE: &str = "55006";

/// A migrated database and the settings of a control plane that uses it (Stories 1.3 and 1.4).
pub struct Store {
    pub database: Database,
    pub object_store: S3Stub,
    pub settings: Settings,
}

impl Store {
    pub async fn create(superuser: &PgPool, label: &str) -> TestResult<Self> {
        let database = Database::create(superuser, label, Missing::Nothing).await?;
        let object_store = S3Stub::start(true)?;
        let run = database
            .owner_settings(&object_store.endpoint())
            .migrate("30s", MIGRATE_LIMIT)?;
        assert_eq!(run.code, Some(0), "migrate:\n{}", run.output);
        let settings = database.app_settings(&object_store.endpoint());
        Ok(Self {
            database,
            object_store,
            settings,
        })
    }

    pub async fn sql(&self) -> TestResult<PgConnection> {
        self.database.superuser().await
    }

    /// A live session row for `role`, as a sign-in would store it; returns the cookie value.
    pub async fn session_for(&self, role: &str) -> TestResult<String> {
        self.session_as(role, &format!("test#{role}")).await
    }

    /// A live session row of the user `user_id` with `role`; returns the cookie value.
    pub async fn session_as(&self, role: &str, user_id: &str) -> TestResult<String> {
        let cookie = format!("{}{}", secret(), secret());
        let statement = "INSERT INTO public.sessions (id_hash, user_id, username, role, expires_at) \
             VALUES (sha256(decode($1, 'hex')), $2, $3, $4, now() + interval '1 hour')";
        sql(statement)
            .bind(&cookie)
            .bind(user_id)
            .bind(format!("{role}-user"))
            .bind(role)
            .execute(&mut self.sql().await?)
            .await?;
        Ok(cookie)
    }
}

/// The one precondition of AC-7 that a database lacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Nothing,
    OwnerCannotCreateSchemas,
    AgeExtension,
    ApplicationLogin,
}

/// A database of the test server and the two logins that `armoury` uses.
pub struct Database {
    admin: PgConnectOptions,
    pub host: String,
    pub port: u16,
    pub name: String,
    pub owner: String,
    pub app: String,
    pub owner_password: String,
    pub app_password: String,
}

impl Database {
    /// What a database administrator does once for an external database (AC-7), less `missing`.
    /// Roles are cluster-wide, so every name is unique to the run.
    pub async fn create(superuser: &PgPool, label: &str, missing: Missing) -> TestResult<Self> {
        let unique = format!("{label}_{}_{}", std::process::id(), nanos());
        let (name, owner, app) = (
            format!("{unique}_db"),
            format!("{unique}_owner"),
            format!("{unique}_app"),
        );
        let (owner_password, app_password) = (secret(), secret());

        run(
            superuser,
            format!(r#"CREATE ROLE "{owner}" LOGIN PASSWORD '{owner_password}'"#),
        )
        .await?;
        if missing != Missing::ApplicationLogin {
            run(
                superuser,
                format!(r#"CREATE ROLE "{app}" LOGIN PASSWORD '{app_password}'"#),
            )
            .await?;
        }
        let create = if missing == Missing::OwnerCannotCreateSchemas {
            format!(r#"CREATE DATABASE "{name}""#)
        } else {
            format!(r#"CREATE DATABASE "{name}" OWNER "{owner}""#)
        };
        run(superuser, create).await?;

        let server = superuser.connect_options();
        let database = Self {
            admin: (*server).clone().database(&name),
            host: server.get_host().to_owned(),
            port: server.get_port(),
            name,
            owner,
            app,
            owner_password,
            app_password,
        };
        if missing != Missing::AgeExtension {
            let mut connection = database.superuser().await?;
            sql("CREATE EXTENSION age").execute(&mut connection).await?;
            // NOTE: the owner of a database cannot use AGE without this grant (probe 2026-12-03).
            let grant = format!(
                r#"GRANT USAGE ON SCHEMA ag_catalog TO "{}" WITH GRANT OPTION"#,
                database.owner
            );
            sql(AssertSqlSafe(grant)).execute(&mut connection).await?;
        }
        Ok(database)
    }

    /// A superuser connection to this database, for the assertions only.
    pub async fn superuser(&self) -> TestResult<PgConnection> {
        Ok(self.admin.connect().await?)
    }

    /// A connection as the owner login, as a migration and the maintenance CronJob have it.
    pub async fn owner(&self) -> TestResult<PgConnection> {
        let options = self
            .admin
            .clone()
            .username(&self.owner)
            .password(&self.owner_password);
        Ok(options.connect().await?)
    }

    /// A connection as the application login.
    pub async fn application(&self) -> TestResult<PgConnection> {
        let options = self
            .admin
            .clone()
            .username(&self.app)
            .password(&self.app_password);
        Ok(options.connect().await?)
    }

    /// Settings for the migration Job: the owner login, and the application login to grant to.
    pub fn owner_settings(&self, s3_endpoint: &str) -> Settings {
        self.settings(&self.owner, &self.owner_password, s3_endpoint)
    }

    /// Settings for the control plane: the application login only.
    pub fn app_settings(&self, s3_endpoint: &str) -> Settings {
        self.settings(&self.app, &self.app_password, s3_endpoint)
    }

    fn settings(&self, user: &str, password: &str, s3_endpoint: &str) -> Settings {
        Settings {
            db_host: self.host.clone(),
            db_port: self.port,
            db_name: self.name.clone(),
            db_user: user.to_owned(),
            db_password: password.to_owned(),
            db_app_user: self.app.clone(),
            s3_endpoint: s3_endpoint.to_owned(),
            s3_secret_access_key: secret(),
            air_gapped: false,
            admin_username: super::ADMIN.to_owned(),
            admin_password: secret(),
            master_key: format!("{}{}", secret(), secret()),
            serve_env: Vec::new(),
        }
    }
}

/// NOTE: 300 kept databases filled the disk of the CI node, which then evicted the test Pod (DW-203).
impl Drop for Database {
    fn drop(&mut self) {
        let server = self.admin.clone().database("postgres");
        // No `WITH (FORCE)`: a connection that the server cuts ends the workstation's port-forward.
        let statement = format!(r#"DROP DATABASE IF EXISTS "{}""#, self.name);
        // A thread of its own: a test's runtime cannot block on a future inside `drop`.
        let dropped = std::thread::spawn(move || -> TestResult<()> {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            runtime.block_on(async {
                let mut connection = server.connect().await?;
                // The server needs a moment to see that the killed control plane is gone.
                for _ in 0..DROP_ATTEMPTS {
                    match sqlstate(&mut connection, &statement).await?.as_deref() {
                        None => return Ok(()),
                        Some(OBJECT_IN_USE) => tokio::time::sleep(DROP_PAUSE).await,
                        Some(state) => return Err(format!("SQLSTATE {state}").into()),
                    }
                }
                Err("the database is still in use".into())
            })
        })
        .join();
        // Best effort: a database that stays must not fail a test that passed.
        if !matches!(dropped, Ok(Ok(()))) {
            eprintln!(
                "could not drop the test database {}: {dropped:?}",
                self.name
            );
        }
    }
}

/// Runs `statement` and gives the SQLSTATE of its refusal, or `None` when it ran; a failure that
/// is not an answer of the database is an error.
pub async fn sqlstate(
    connection: &mut PgConnection,
    statement: &str,
) -> TestResult<Option<String>> {
    match sql(AssertSqlSafe(statement.to_owned()))
        .execute(connection)
        .await
    {
        Ok(_) => Ok(None),
        Err(sqlx::Error::Database(error)) => Ok(error.code().map(|code| code.into_owned())),
        Err(error) => Err(error.into()),
    }
}

async fn run(pool: &PgPool, statement: String) -> sqlx::Result<()> {
    // The statements hold only names and passwords that this module generates.
    sql(AssertSqlSafe(statement)).execute(pool).await?;
    Ok(())
}
