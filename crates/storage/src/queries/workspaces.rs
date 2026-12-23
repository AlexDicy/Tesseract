use async_trait::async_trait;
use tesseract_core::{
    Error, Member, Membership, Result, Role, User, UserId, Workspace, WorkspaceId, WorkspaceStorage,
};
use uuid::Uuid;

use super::{Connection, Store, failure};

#[async_trait]
impl WorkspaceStorage for Store {
    async fn create_workspace(&self, workspace: &Workspace, owner: UserId) -> Result<bool> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        let inserted = insert_workspace(&mut transaction, workspace, owner).await?;
        transaction.commit().await.map_err(failure)?;
        Ok(inserted)
    }

    async fn memberships(&self, user: UserId) -> Result<Vec<Membership>> {
        let rows: Vec<(Uuid, String, String)> = sqlx::query_as(
            "SELECT workspaces.id, workspaces.name, memberships.role
             FROM memberships JOIN workspaces ON workspaces.id = memberships.workspace_id
             WHERE memberships.user_id = $1
             ORDER BY workspaces.id",
        )
        .bind(user.0)
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        rows.into_iter()
            .map(|(id, name, role)| {
                let workspace = Workspace { id: WorkspaceId(id), name };
                Ok(Membership { workspace, role: role_from_name(&role)? })
            })
            .collect()
    }

    async fn members(&self, workspace: WorkspaceId) -> Result<Vec<Member>> {
        let rows: Vec<(Uuid, String, String)> = sqlx::query_as(
            "SELECT users.id, users.name, memberships.role
             FROM memberships JOIN users ON users.id = memberships.user_id
             WHERE memberships.workspace_id = $1
             ORDER BY users.name_lower",
        )
        .bind(workspace.0)
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        rows.into_iter()
            .map(|(id, name, role)| {
                Ok(Member { user: User { id: UserId(id), name }, role: role_from_name(&role)? })
            })
            .collect()
    }

    async fn set_role(&self, workspace: WorkspaceId, user: UserId, role: Role) -> Result<()> {
        let mut connection = self.pool.acquire().await.map_err(failure)?;
        upsert_role(&mut connection, workspace, user, role).await
    }

    async fn remove_member(&self, workspace: WorkspaceId, user: UserId) -> Result<()> {
        sqlx::query("DELETE FROM memberships WHERE workspace_id = $1 AND user_id = $2")
            .bind(workspace.0)
            .bind(user.0)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(())
    }
}

pub async fn insert_workspace(
    connection: &mut Connection,
    workspace: &Workspace,
    owner: UserId,
) -> Result<bool> {
    let result = sqlx::query(
        "INSERT INTO workspaces (id, name) VALUES ($1, $2) ON CONFLICT (id) DO NOTHING",
    )
    .bind(workspace.id.0)
    .bind(&workspace.name)
    .execute(&mut *connection)
    .await
    .map_err(failure)?;
    if result.rows_affected() == 0 {
        return Ok(false);
    }
    upsert_role(connection, workspace.id, owner, Role::Owner).await?;
    Ok(true)
}

async fn upsert_role(
    connection: &mut Connection,
    workspace: WorkspaceId,
    user: UserId,
    role: Role,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO memberships (user_id, workspace_id, role) VALUES ($1, $2, $3)
         ON CONFLICT (user_id, workspace_id) DO UPDATE SET role = excluded.role",
    )
    .bind(user.0)
    .bind(workspace.0)
    .bind(role_name(role))
    .execute(connection)
    .await
    .map_err(failure)?;
    Ok(())
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Reader => "reader",
        Role::Editor => "editor",
        Role::Owner => "owner",
    }
}

fn role_from_name(name: &str) -> Result<Role> {
    match name {
        "reader" => Ok(Role::Reader),
        "editor" => Ok(Role::Editor),
        "owner" => Ok(Role::Owner),
        _ => Err(Error::storage(format!("unknown role: {name}"))),
    }
}
