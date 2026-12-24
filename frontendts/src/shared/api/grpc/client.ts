import { GrpcWebFetchTransport } from "@protobuf-ts/grpcweb-transport";
import type { RpcInterceptor } from "@protobuf-ts/runtime-rpc";
import { browser } from "$app/environment";
import { env } from "$env/dynamic/public";
import { clinicSubdomainFromHost, sessionClinic } from "../../lib/clinic-link";
import { sessionTokens } from "../session/session";
import { grpcBaseUrl } from "./base-url";
import {
  ClinicApiClient,
  ClinicSubscriptionApiClient,
  PatientApiClient,
  PublicSchedulingApiClient,
  SchedulingApiClient,
  SupportAccessApiClient,
  UserApiClient,
} from "./generated/api.client";

/** Operaciones que no llevan token de acceso. */
const PUBLIC_METHODS = new Set([
  "SignUp",
  "SignIn",
  "RefreshSession",
  // `PublicSchedulingApi`: la agenda pública de una clínica.
  "FindClinicByDomain",
  "GetClinic",
  "ListPractitioners",
  "GetAvailability",
]);

/** Las llamadas de pacientes actúan en la clínica por la que se entró. */
const clinicInterceptor: RpcInterceptor = {
  interceptUnary(next, method, input, options) {
    if (method.service.typeName.endsWith("PatientApi") && !options.meta?.["x-subdomain"]) {
      const host = browser ? window.location.hostname : "";
      const clinic =
        clinicSubdomainFromHost(host, env.PUBLIC_APP_DOMAIN || "clickcare.com") || sessionClinic();
      if (clinic) {
        return next(method, input, { ...options, meta: { ...options.meta, "x-subdomain": clinic } });
      }
    }
    return next(method, input, options);
  },
};

/** Agrega `authorization: Bearer <token>` a toda llamada protegida. */
const sessionInterceptor: RpcInterceptor = {
  interceptUnary(next, method, input, options) {
    const token = sessionTokens.get()?.accessToken;
    if (!token || PUBLIC_METHODS.has(method.name)) {
      return next(method, input, options);
    }
    return next(method, input, {
      ...options,
      meta: { ...options.meta, authorization: `Bearer ${token}` },
    });
  },
};

export const grpcTransport = new GrpcWebFetchTransport({
  baseUrl: grpcBaseUrl,
  format: "binary",
  interceptors: [sessionInterceptor, clinicInterceptor],
});

export const patientApiClient = new PatientApiClient(grpcTransport);
export const userApiClient = new UserApiClient(grpcTransport);
export const clinicApiClient = new ClinicApiClient(grpcTransport);
export const schedulingApiClient = new SchedulingApiClient(grpcTransport);
export const publicSchedulingApiClient = new PublicSchedulingApiClient(grpcTransport);
export const supportAccessApiClient = new SupportAccessApiClient(grpcTransport);
export const clinicSubscriptionApiClient = new ClinicSubscriptionApiClient(grpcTransport);
