import type {
  AuditLog,
  AuthResponse,
  AutomationExecStep,
  AutomationRun,
  AutomationStep,
  AutomationWorkflow,
  BackupFile,
  Campaign,
  CampaignPreflight,
  Contact,
  ContactList,
  ContactTag,
  CustomFieldDef,
  EmailTemplate,
  GlobalMetrics,
  ImportPlacesContactsResponse,
  Integration,
  MessageJob,
  MessageRecord,
  PlacesListResponse,
  Profile,
  ProfileMember,
  ProfileMetrics,
  ProfileSettings,
  SearchPlacesResponse,
  SetupStatusResponse,
  SuppressionEntry,
  SystemHealth,
  SystemSettings,
  UserSummary,
  WhatsAppTemplate,
} from "./types";

export function getApiBase(): string {
  const configured = process.env.NEXT_PUBLIC_API_URL?.trim();
  const isBrowser = typeof window !== "undefined";
  const isLocalHost =
    isBrowser &&
    (window.location.hostname === "localhost" || window.location.hostname === "127.0.0.1");

  if (configured) {
    const isConfiguredLocal =
      /^https?:\/\/(localhost|127\.0\.0\.1)(:\d+)?(\/|$)/i.test(configured);
    if (!isBrowser || isLocalHost || !isConfiguredLocal) {
      return configured.replace(/\/$/, "");
    }
  }

  return isLocalHost ? "http://localhost:8080/api/v1" : "/api/v1";
}

const ACCESS_KEY = "orqio_access_token";
const REFRESH_KEY = "orqio_refresh_token";
const CSRF_KEY = "orqio_csrf_token";

export function getStoredTokens() {
  if (typeof window === "undefined") return { access: null, refresh: null, csrf: null };
  return {
    access: localStorage.getItem(ACCESS_KEY),
    refresh: localStorage.getItem(REFRESH_KEY),
    csrf: localStorage.getItem(CSRF_KEY),
  };
}

export function setStoredTokens(auth: AuthResponse) {
  if (typeof window === "undefined") return;
  localStorage.setItem(ACCESS_KEY, auth.access_token);
  localStorage.setItem(REFRESH_KEY, auth.refresh_token);
  localStorage.setItem(CSRF_KEY, auth.csrf_token);
}

export function clearStoredTokens() {
  if (typeof window === "undefined") return;
  localStorage.removeItem(ACCESS_KEY);
  localStorage.removeItem(REFRESH_KEY);
  localStorage.removeItem(CSRF_KEY);
}

export class ApiClientError extends Error {
  status: number;
  code: string;
  constructor(status: number, code: string, message: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

let refreshPromise: Promise<boolean> | null = null;

async function tryRefresh(): Promise<boolean> {
  if (refreshPromise) return refreshPromise;
  refreshPromise = (async () => {
    const { refresh } = getStoredTokens();
    if (!refresh) return false;
    try {
      const res = await fetch(`${getApiBase()}/auth/refresh`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        credentials: "include",
        body: JSON.stringify({ refresh_token: refresh }),
      });
      if (!res.ok) {
        clearStoredTokens();
        return false;
      }
      const data: AuthResponse = await res.json();
      setStoredTokens(data);
      return true;
    } catch {
      clearStoredTokens();
      return false;
    } finally {
      refreshPromise = null;
    }
  })();
  return refreshPromise;
}

export async function apiFetch<T>(
  path: string,
  init: RequestInit = {},
  retry = true
): Promise<T> {
  const { access, csrf } = getStoredTokens();
  const headers = new Headers(init.headers);
  if (access && !headers.has("Authorization")) {
    headers.set("Authorization", `Bearer ${access}`);
  }
  if (csrf && !headers.has("x-csrf-token")) {
    headers.set("x-csrf-token", csrf);
  }
  if (init.body && typeof init.body === "string" && !headers.has("Content-Type")) {
    headers.set("Content-Type", "application/json");
  }

  const res = await fetch(`${getApiBase()}${path}`, {
    ...init,
    headers,
    credentials: "include",
  });

  if (res.status === 401 && retry && !path.startsWith("/auth/")) {
    const refreshed = await tryRefresh();
    if (refreshed) {
      return apiFetch<T>(path, init, false);
    }
  }

  if (!res.ok) {
    let code = "http_error";
    let msg = res.statusText || "Request failed";
    try {
      const body = await res.json();
      if (body?.error?.message) {
        code = body.error.code || code;
        msg = body.error.message;
      }
    } catch {
      // ignore parse failure
    }
    throw new ApiClientError(res.status, code, msg);
  }

  const ct = res.headers.get("content-type") || "";
  if (ct.includes("application/json")) {
    return (await res.json()) as T;
  }
  return (await res.text()) as unknown as T;
}

export const api = {
  // Auth
  setupStatus: () => apiFetch<SetupStatusResponse>("/auth/setup-status"),
  register: async (payload: { email: string; full_name: string; password: string }) => {
    const res = await apiFetch<AuthResponse>("/auth/register", {
      method: "POST",
      body: JSON.stringify(payload),
    });
    setStoredTokens(res);
    return res;
  },
  login: async (payload: { email: string; password: string }) => {
    const res = await apiFetch<AuthResponse>("/auth/login", {
      method: "POST",
      body: JSON.stringify(payload),
    });
    setStoredTokens(res);
    return res;
  },
  logout: async () => {
    const { refresh } = getStoredTokens();
    try {
      await apiFetch("/auth/logout", {
        method: "POST",
        body: JSON.stringify({ refresh_token: refresh ?? undefined }),
      });
    } finally {
      clearStoredTokens();
    }
  },
  me: () => apiFetch<UserSummary>("/auth/me"),
  forgotPassword: (email: string) =>
    apiFetch<{ ok: boolean; message: string; simulation_reset_token?: string }>(
      "/auth/forgot-password",
      { method: "POST", body: JSON.stringify({ email }) }
    ),
  resetPassword: (token: string, new_password: string) =>
    apiFetch<{ ok: boolean }>("/auth/reset-password", {
      method: "POST",
      body: JSON.stringify({ token, new_password }),
    }),

  // Profiles
  listProfiles: () => apiFetch<Profile[]>("/profiles"),
  createProfile: (payload: {
    name: string;
    description?: string;
    profile_type?: string;
    timezone?: string;
    logo_url?: string | null;
  }) => apiFetch<Profile>("/profiles", { method: "POST", body: JSON.stringify(payload) }),
  getProfile: (id: string) => apiFetch<Profile>(`/profiles/${id}`),
  updateProfile: (id: string, payload: Partial<Profile>) =>
    apiFetch<Profile>(`/profiles/${id}`, { method: "PATCH", body: JSON.stringify(payload) }),
  deleteProfile: (id: string) =>
    apiFetch<{ deleted: boolean }>(`/profiles/${id}`, { method: "DELETE" }),
  switchProfile: (id: string) =>
    apiFetch<{ active_profile: Profile; role: string }>(`/profiles/${id}/switch`, {
      method: "POST",
    }),
  getProfileSettings: (id: string) => apiFetch<ProfileSettings>(`/profiles/${id}/settings`),
  updateProfileSettings: (id: string, payload: Partial<ProfileSettings>) =>
    apiFetch<ProfileSettings>(`/profiles/${id}/settings`, {
      method: "PATCH",
      body: JSON.stringify(payload),
    }),
  listMembers: (id: string) => apiFetch<ProfileMember[]>(`/profiles/${id}/members`),
  upsertMember: (
    id: string,
    payload: { user_id: string; role_name: string; permissions_json?: unknown[] }
  ) =>
    apiFetch<ProfileMember>(`/profiles/${id}/members`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  removeMember: (id: string, userId: string) =>
    apiFetch<{ removed: boolean }>(`/profiles/${id}/members/${userId}`, { method: "DELETE" }),
  exportProfile: (id: string) => apiFetch<Record<string, unknown>>(`/profiles/${id}/export`),
  importProfile: (bundle: Record<string, unknown>) =>
    apiFetch<Profile>("/profiles/import", { method: "POST", body: JSON.stringify(bundle) }),

  // Email
  getEmailIntegrations: (id: string) => apiFetch<Integration[]>(`/profiles/${id}/integrations/email`),
  connectGoogleEmail: (
    id: string,
    payload: {
      sender_name?: string;
      sender_email?: string;
      reply_to_email?: string;
      signature?: string;
      redirect_after?: string;
      oauth_client_id?: string;
      oauth_client_secret?: string;
      oauth_redirect_uri?: string;
      simulated_email?: string;
    }
  ) =>
    apiFetch<{
      authorization_url?: string | null;
      simulated_connected: boolean;
      integration?: Integration | null;
    }>(`/profiles/${id}/integrations/email/google/connect`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  configureSmtp: (
    id: string,
    payload: {
      is_enabled: boolean;
      host: string;
      port: number;
      username: string;
      password?: string;
      use_tls: boolean;
      sender_name?: string;
      sender_email: string;
      reply_to_email?: string;
      signature?: string;
    }
  ) =>
    apiFetch<Integration>(`/profiles/${id}/integrations/email/smtp`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  updateEmailIdentity: (
    id: string,
    payload: {
      provider: string;
      is_enabled?: boolean;
      sender_name?: string;
      sender_email?: string;
      reply_to_email?: string;
      signature?: string;
    }
  ) =>
    apiFetch<Integration>(`/profiles/${id}/integrations/email/identity`, {
      method: "PATCH",
      body: JSON.stringify(payload),
    }),
  disconnectEmail: (id: string, provider: string) =>
    apiFetch<{ disconnected: boolean }>(
      `/profiles/${id}/integrations/email/disconnect/${provider}`,
      { method: "POST" }
    ),
  testEmail: (id: string, payload: { provider?: string; to?: string }) =>
    apiFetch<{ ok: boolean; message: string }>(`/profiles/${id}/integrations/email/test`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  sendEmail: (
    id: string,
    payload: {
      contact_id?: string;
      to: string;
      subject: string;
      html_body?: string;
      text_body?: string;
      provider?: string;
      scheduled_at?: string;
    }
  ) =>
    apiFetch<MessageJob>(`/profiles/${id}/email/send`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),

  // WhatsApp
  getWhatsAppIntegration: (id: string) =>
    apiFetch<Integration[]>(`/profiles/${id}/integrations/whatsapp`),
  connectWhatsApp: (
    id: string,
    payload: {
      is_enabled: boolean;
      app_id: string;
      app_secret?: string;
      waba_id: string;
      phone_number_id: string;
      access_token?: string;
      graph_api_version: string;
      webhook_verify_token: string;
      display_label?: string;
    }
  ) =>
    apiFetch<Integration>(`/profiles/${id}/integrations/whatsapp/connect`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  disconnectWhatsApp: (id: string) =>
    apiFetch<{ disconnected: boolean }>(`/profiles/${id}/integrations/whatsapp/disconnect`, {
      method: "POST",
    }),
  testWhatsApp: (id: string) =>
    apiFetch<{ ok: boolean; message: string }>(`/profiles/${id}/integrations/whatsapp/test`, {
      method: "POST",
    }),
  syncWhatsAppTemplates: (id: string) =>
    apiFetch<WhatsAppTemplate[]>(`/profiles/${id}/integrations/whatsapp/sync-templates`, {
      method: "POST",
    }),
  sendWhatsApp: (
    id: string,
    payload: {
      contact_id?: string;
      to_phone: string;
      message: Record<string, unknown>;
      customer_service_window_open?: boolean;
      scheduled_at?: string;
    }
  ) =>
    apiFetch<MessageJob>(`/profiles/${id}/whatsapp/send`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),

  // CRM
  listContacts: (
    id: string,
    params?: { search?: string; list_id?: string; tag_id?: string; limit?: number; offset?: number }
  ) => {
    const sp = new URLSearchParams();
    if (params?.search) sp.set("search", params.search);
    if (params?.list_id) sp.set("list_id", params.list_id);
    if (params?.tag_id) sp.set("tag_id", params.tag_id);
    if (params?.limit) sp.set("limit", String(params.limit));
    if (params?.offset) sp.set("offset", String(params.offset));
    const q = sp.toString();
    return apiFetch<{ items: Contact[]; total: number }>(
      `/profiles/${id}/contacts${q ? `?${q}` : ""}`
    );
  },
  createContact: (id: string, payload: Record<string, unknown>) =>
    apiFetch<Contact>(`/profiles/${id}/contacts`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  getContactTimeline: (id: string, contactId: string) =>
    apiFetch<{
      contact: Contact;
      tags: ContactTag[];
      consent_history: Array<{ id: string; channel: string; status: string; source: string; recorded_at: string }>;
      messages: MessageRecord[];
    }>(`/profiles/${id}/contacts/${contactId}`),
  updateContact: (id: string, contactId: string, payload: Record<string, unknown>) =>
    apiFetch<Contact>(`/profiles/${id}/contacts/${contactId}`, {
      method: "PATCH",
      body: JSON.stringify(payload),
    }),
  deleteContact: (id: string, contactId: string) =>
    apiFetch<{ deleted: boolean }>(`/profiles/${id}/contacts/${contactId}`, { method: "DELETE" }),
  importContactsCsv: (
    id: string,
    payload: { csv_content: string; email_opt_in: boolean; whatsapp_opt_in: boolean; list_id?: string }
  ) =>
    apiFetch<{ imported: number; skipped: number; errors: string[] }>(
      `/profiles/${id}/contacts/import`,
      { method: "POST", body: JSON.stringify(payload) }
    ),
  exportContactsCsv: (id: string) => apiFetch<string>(`/profiles/${id}/contacts/export`),
  bulkContacts: (id: string, payload: Record<string, unknown>) =>
    apiFetch<{ affected: number }>(`/profiles/${id}/contacts/bulk`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  listContactLists: (id: string) => apiFetch<ContactList[]>(`/profiles/${id}/lists`),
  createContactList: (id: string, payload: { name: string; description?: string }) =>
    apiFetch<ContactList>(`/profiles/${id}/lists`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  addMemberToList: (id: string, listId: string, contactId: string) =>
    apiFetch<{ added: boolean }>(`/profiles/${id}/lists/${listId}/members/${contactId}`, {
      method: "POST",
    }),
  listTags: (id: string) => apiFetch<ContactTag[]>(`/profiles/${id}/tags`),
  createTag: (id: string, payload: { name: string; color?: string }) =>
    apiFetch<ContactTag>(`/profiles/${id}/tags`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  assignTag: (id: string, contactId: string, tagId: string) =>
    apiFetch<{ assigned: boolean }>(`/profiles/${id}/contacts/${contactId}/tags/${tagId}`, {
      method: "POST",
    }),
  listCustomFields: (id: string) => apiFetch<CustomFieldDef[]>(`/profiles/${id}/custom-fields`),
  upsertCustomField: (id: string, payload: Record<string, unknown>) =>
    apiFetch<CustomFieldDef>(`/profiles/${id}/custom-fields`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  listSuppressions: (id: string) => apiFetch<SuppressionEntry[]>(`/profiles/${id}/suppressions`),
  addSuppression: (id: string, payload: { channel: string; identifier: string; reason: string }) =>
    apiFetch<SuppressionEntry>(`/profiles/${id}/suppressions`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  removeSuppression: (id: string, entryId: string) =>
    apiFetch<{ deleted: boolean }>(`/profiles/${id}/suppressions/${entryId}`, {
      method: "DELETE",
    }),

  // Templates
  listTemplates: (id: string) =>
    apiFetch<{ email_templates: EmailTemplate[]; whatsapp_templates: WhatsAppTemplate[] }>(
      `/profiles/${id}/templates`
    ),
  createEmailTemplate: (id: string, payload: Record<string, unknown>) =>
    apiFetch<EmailTemplate>(`/profiles/${id}/templates`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  updateEmailTemplate: (id: string, templateId: string, payload: Record<string, unknown>) =>
    apiFetch<EmailTemplate>(`/profiles/${id}/templates/${templateId}`, {
      method: "PATCH",
      body: JSON.stringify(payload),
    }),
  deleteEmailTemplate: (id: string, templateId: string) =>
    apiFetch<{ deleted: boolean }>(`/profiles/${id}/templates/${templateId}`, {
      method: "DELETE",
    }),
  duplicateEmailTemplate: (id: string, templateId: string) =>
    apiFetch<EmailTemplate>(`/profiles/${id}/templates/${templateId}/duplicate`, {
      method: "POST",
    }),
  previewEmailTemplate: (
    id: string,
    payload: {
      subject: string;
      html_body: string;
      text_body: string;
      variables: Record<string, string>;
      strict: boolean;
    }
  ) =>
    apiFetch<{
      subject: string;
      html_body: string;
      text_body: string;
      detected_variables: string[];
      missing_variables: string[];
    }>(`/profiles/${id}/templates/preview`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  testSendTemplate: (
    id: string,
    templateId: string,
    payload: { to_email: string; variables: Record<string, string> }
  ) =>
    apiFetch<MessageJob>(`/profiles/${id}/templates/${templateId}/test-send`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  upsertWhatsAppTemplate: (id: string, payload: Record<string, unknown>) =>
    apiFetch<WhatsAppTemplate>(`/profiles/${id}/templates/whatsapp`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  deleteWhatsAppTemplate: (id: string, templateId: string) =>
    apiFetch<{ deleted: boolean }>(`/profiles/${id}/templates/whatsapp/${templateId}`, {
      method: "DELETE",
    }),

  // Campaigns
  listCampaigns: (id: string) => apiFetch<Campaign[]>(`/profiles/${id}/campaigns`),
  createCampaign: (id: string, payload: Record<string, unknown>) =>
    apiFetch<Campaign>(`/profiles/${id}/campaigns`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  preflightCampaign: (id: string, campaignId: string) =>
    apiFetch<CampaignPreflight>(`/profiles/${id}/campaigns/${campaignId}/preflight`),
  testCampaign: (id: string, campaignId: string, to: string) =>
    apiFetch<MessageJob>(`/profiles/${id}/campaigns/${campaignId}/test`, {
      method: "POST",
      body: JSON.stringify({ to }),
    }),
  startCampaign: (id: string, campaignId: string) =>
    apiFetch<Campaign>(`/profiles/${id}/campaigns/${campaignId}/start`, { method: "POST" }),
  pauseCampaign: (id: string, campaignId: string) =>
    apiFetch<Campaign>(`/profiles/${id}/campaigns/${campaignId}/pause`, { method: "POST" }),
  resumeCampaign: (id: string, campaignId: string) =>
    apiFetch<Campaign>(`/profiles/${id}/campaigns/${campaignId}/resume`, { method: "POST" }),
  cancelCampaign: (id: string, campaignId: string) =>
    apiFetch<Campaign>(`/profiles/${id}/campaigns/${campaignId}/cancel`, { method: "POST" }),

  // Automations
  listAutomations: (id: string) => apiFetch<AutomationWorkflow[]>(`/profiles/${id}/automations`),
  createAutomation: (id: string, payload: Record<string, unknown>) =>
    apiFetch<{ workflow: AutomationWorkflow; steps: AutomationStep[] }>(
      `/profiles/${id}/automations`,
      { method: "POST", body: JSON.stringify(payload) }
    ),
  getAutomation: (id: string, automationId: string) =>
    apiFetch<{ workflow: AutomationWorkflow; steps: AutomationStep[] }>(
      `/profiles/${id}/automations/${automationId}`
    ),
  updateAutomation: (id: string, automationId: string, payload: Record<string, unknown>) =>
    apiFetch<{ workflow: AutomationWorkflow; steps: AutomationStep[] }>(
      `/profiles/${id}/automations/${automationId}`,
      { method: "PATCH", body: JSON.stringify(payload) }
    ),
  deleteAutomation: (id: string, automationId: string) =>
    apiFetch<{ deleted: boolean }>(`/profiles/${id}/automations/${automationId}`, {
      method: "DELETE",
    }),
  duplicateAutomation: (id: string, automationId: string) =>
    apiFetch<{ workflow: AutomationWorkflow; steps: AutomationStep[] }>(
      `/profiles/${id}/automations/${automationId}/duplicate`,
      { method: "POST" }
    ),
  executeAutomation: (
    id: string,
    automationId: string,
    payload: { contact_id?: string; context_json?: Record<string, unknown>; is_dry_run?: boolean }
  ) =>
    apiFetch<AutomationRun>(`/profiles/${id}/automations/${automationId}/execute`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  pauseAutomation: (id: string, automationId: string) =>
    apiFetch<AutomationWorkflow>(`/profiles/${id}/automations/${automationId}/pause`, {
      method: "POST",
    }),
  resumeAutomation: (id: string, automationId: string) =>
    apiFetch<AutomationWorkflow>(`/profiles/${id}/automations/${automationId}/resume`, {
      method: "POST",
    }),
  listAutomationRuns: (id: string, workflowId?: string) =>
    apiFetch<AutomationRun[]>(
      `/profiles/${id}/automations/runs${workflowId ? `?workflow_id=${workflowId}` : ""}`
    ),
  listRunSteps: (id: string, runId: string) =>
    apiFetch<AutomationExecStep[]>(`/profiles/${id}/automations/runs/${runId}/steps`),

  // System & Analytics
  systemHealth: () => apiFetch<SystemHealth>("/system/health"),
  globalMetrics: (days = 14) => apiFetch<GlobalMetrics>(`/system/metrics?days=${days}`),
  profileMetrics: (id: string, days = 14) =>
    apiFetch<ProfileMetrics>(`/profiles/${id}/metrics?days=${days}`),
  systemActivity: () => apiFetch<AuditLog[]>("/system/activity"),
  globalJobs: () => apiFetch<MessageJob[]>("/system/jobs"),
  profileJobs: (id: string, status?: string) =>
    apiFetch<MessageJob[]>(`/profiles/${id}/jobs${status ? `?status=${status}` : ""}`),
  cancelProfileJob: (id: string, jobId: string) =>
    apiFetch<{ cancelled: boolean }>(`/profiles/${id}/jobs/${jobId}/cancel`, { method: "POST" }),
  profileMessages: (id: string, channel?: string) =>
    apiFetch<MessageRecord[]>(
      `/profiles/${id}/messages${channel ? `?channel=${channel}` : ""}`
    ),
  getSystemSettings: () => apiFetch<SystemSettings>("/system/settings"),
  updateSystemSettings: (
    payload: Partial<SystemSettings> & {
      provider_secrets?: Record<string, string>;
      clear_secrets?: string[];
    }
  ) =>
    apiFetch<SystemSettings>("/system/settings", {
      method: "PATCH",
      body: JSON.stringify(payload),
    }),
  listUsers: () => apiFetch<UserSummary[]>("/system/users"),
  createUser: (payload: {
    email: string;
    full_name: string;
    password: string;
    global_role: string;
  }) => apiFetch<UserSummary>("/system/users", { method: "POST", body: JSON.stringify(payload) }),
  updateUser: (
    userId: string,
    payload: { full_name?: string; global_role?: string; is_active?: boolean }
  ) =>
    apiFetch<UserSummary>(`/system/users/${userId}`, {
      method: "PATCH",
      body: JSON.stringify(payload),
    }),
  listBackups: () => apiFetch<BackupFile[]>("/system/backups"),
  triggerBackup: () => apiFetch<BackupFile>("/system/backups", { method: "POST" }),

  // Google Maps & Places Discovery
  getMapsIntegration: (id: string) =>
    apiFetch<Integration[]>(`/profiles/${id}/integrations/maps`),
  connectMapsIntegration: (
    id: string,
    payload: {
      places_api_key?: string;
      maps_js_api_key?: string;
      display_label?: string;
      default_location?: string;
      default_radius_meters?: number;
      is_enabled?: boolean;
    }
  ) =>
    apiFetch<Integration>(`/profiles/${id}/integrations/maps/connect`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  disconnectMapsIntegration: (id: string) =>
    apiFetch<{ disconnected: boolean }>(`/profiles/${id}/integrations/maps/disconnect`, {
      method: "POST",
    }),
  testMapsIntegration: (id: string) =>
    apiFetch<{ ok: boolean; message: string; simulation_used: boolean }>(
      `/profiles/${id}/integrations/maps/test`,
      { method: "POST" }
    ),
  searchPlaces: (
    id: string,
    payload: {
      query: string;
      category?: string;
      latitude?: number;
      longitude?: number;
      radius_meters?: number;
      max_results?: number;
      enrich_emails?: boolean;
    }
  ) =>
    apiFetch<SearchPlacesResponse>(`/profiles/${id}/places/search`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  listPlaces: (
    id: string,
    params?: { category?: string; search?: string; imported?: string; limit?: number; offset?: number }
  ) => {
    const qs = new URLSearchParams();
    if (params?.category && params.category !== "all") qs.set("category", params.category);
    if (params?.search) qs.set("search", params.search);
    if (params?.imported && params.imported !== "all") qs.set("imported", params.imported);
    if (params?.limit) qs.set("limit", String(params.limit));
    if (params?.offset) qs.set("offset", String(params.offset));
    const q = qs.toString();
    return apiFetch<PlacesListResponse>(`/profiles/${id}/places${q ? `?${q}` : ""}`);
  },
  importPlacesToContacts: (
    id: string,
    payload: {
      place_ids: string[];
      list_id?: string;
      list_name?: string;
      tag_by_category?: boolean;
      email_opt_in?: boolean;
      whatsapp_opt_in?: boolean;
    }
  ) =>
    apiFetch<ImportPlacesContactsResponse>(`/profiles/${id}/places/import-contacts`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  deletePlace: (id: string, placeId: string) =>
    apiFetch<{ deleted: boolean }>(`/profiles/${id}/places/${placeId}`, { method: "DELETE" }),
  clearPlaces: (id: string) =>
    apiFetch<{ removed: number }>(`/profiles/${id}/places`, { method: "DELETE" }),
};
