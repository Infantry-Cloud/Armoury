//! The watch scope: one namespace (`agent.watch.scope=namespace`) or every namespace of the cluster.

use kube::{Api, Resource};

/// Set in namespace scope: the agent reads only this namespace.
const NAMESPACE: &str = "ARMOURY_WATCH_NAMESPACE";

/// The one namespace to watch; `None` in cluster scope.
pub fn namespace_from_env() -> Option<String> {
    std::env::var(NAMESPACE)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

/// The resource in `namespace`, or in every namespace.
pub(super) fn api<K>(client: kube::Client, namespace: Option<&str>) -> Api<K>
where
    K: Resource<Scope = k8s_openapi::NamespaceResourceScope>,
    K::DynamicType: Default,
{
    match namespace {
        Some(namespace) => Api::namespaced(client, namespace),
        None => Api::all(client),
    }
}
