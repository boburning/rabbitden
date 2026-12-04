use rabbitden_core::AndroidTreeAddress;
use serde::{Deserialize, Serialize};
use tauri::{
    Manager, Runtime,
    plugin::{Builder, PluginHandle, TauriPlugin, mobile::PluginInvokeError},
};

pub struct AndroidLibrary<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> Clone for AndroidLibrary<R> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PickRequest<'a> {
    database_path: &'a str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedFolder {
    pub root_id: Option<String>,
}

#[derive(Deserialize)]
struct GrantList {
    grants: Vec<AndroidTreeAddress>,
}

impl<R: Runtime> AndroidLibrary<R> {
    pub async fn pick_folder(
        &self,
        database_path: &str,
    ) -> Result<PickedFolder, PluginInvokeError> {
        self.0
            .run_mobile_plugin_async("pickFolder", PickRequest { database_path })
            .await
    }

    pub async fn retained_grants(&self) -> Result<Vec<AndroidTreeAddress>, PluginInvokeError> {
        let result: GrantList = self.0.run_mobile_plugin_async("retainedGrants", ()).await?;
        Ok(result.grants)
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("android-library")
        .setup(|app, api| {
            let handle = api.register_android_plugin(
                "io.github.boburning.rabbitden.androidlibrary",
                "AndroidLibraryPlugin",
            )?;
            app.manage(AndroidLibrary(handle));
            Ok(())
        })
        .build()
}
