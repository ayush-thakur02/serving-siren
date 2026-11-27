{{- define "tinyserve.name" -}}
{{- default .Chart.Name .Values.nameOverride | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{- define "tinyserve.fullname" -}}
{{- printf "%s-%s" .Release.Name (include "tinyserve.name" .) | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{- define "tinyserve.labels" -}}
app.kubernetes.io/name: {{ include "tinyserve.name" . }}
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
{{- end -}}
