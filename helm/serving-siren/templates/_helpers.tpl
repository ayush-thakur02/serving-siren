{{- define "serving-siren.name" -}}
{{- default .Chart.Name .Values.nameOverride | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{- define "serving-siren.fullname" -}}
{{- printf "%s-%s" .Release.Name (include "serving-siren.name" .) | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{- define "serving-siren.labels" -}}
app.kubernetes.io/name: {{ include "serving-siren.name" . }}
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
{{- end -}}
