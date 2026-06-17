import { useAuth } from "../modules/rbac/AuthProvider";

/**
 * Hook to check if the current user has permission to perform a specific action
 * on a given UI component.
 *
 * @param componentSlug The slug of the component (e.g., "leave-approvals")
 * @param action The action (e.g., "approve", "create", "read", "update")
 * @returns boolean true if the action is permitted, false otherwise
 */
export function useActionPermission(componentSlug: string, action: string): boolean {
  const { session } = useAuth();
  if (!session) return false;

  const matchStr = `${componentSlug.toLowerCase()}:${action.toUpperCase()}`;
  return session.permissions.some((p) => p.toLowerCase() === matchStr);
}
